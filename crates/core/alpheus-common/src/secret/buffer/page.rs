//! The page a password buffer owns: whole pages of the running kernel, allocated aligned to them.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::ptr::NonNull;

/// What the page size is when the system will not say (the x86 and most ARM kernels' size).
const DEFAULT_PAGE: usize = 4096;

/// `size` zeroed bytes at the start of pages of their own: the allocation is aligned to the
/// system's page size and as long as whole pages, so `munlock` (which works on whole pages and is
/// not counted) never reaches another buffer's bytes, on a 4 KiB kernel or a 16 KiB one. Moving
/// a `Secret` moves a pointer to it.
pub(super) struct Page {
    ptr: NonNull<u8>,
    layout: Layout,
    size: usize,
}

impl Page {
    /// A zeroed buffer of `size` bytes on pages of its own (at least one).
    pub(super) fn new(size: usize) -> Page {
        // SAFETY: sysconf(3) has no preconditions.
        let page =
            usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok().filter(|p| p.is_power_of_two()).unwrap_or(DEFAULT_PAGE);
        let Ok(layout) = Layout::from_size_align(size.max(1).next_multiple_of(page), page) else { handle_alloc_error(Layout::new::<u8>()) };
        // SAFETY: `layout` has a non-zero size.
        let Some(ptr) = NonNull::new(unsafe { alloc_zeroed(layout) }) else { handle_alloc_error(layout) };
        Page { ptr, layout, size }
    }

    /// The typed part's room: `size` bytes.
    pub(super) fn bytes(&self) -> &[u8] {
        // SAFETY: `ptr` is a live allocation of at least `size` initialised (zeroed) bytes, and `&self`
        // forbids a writer.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.size) }
    }

    pub(super) fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as `bytes`, and `&mut self` makes the borrow exclusive.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.size) }
    }

    /// The start and the length of every page the buffer owns: what is locked and unlocked.
    pub(super) fn span(&self) -> (*const u8, usize) {
        (self.ptr.as_ptr(), self.layout.size())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: allocated by `new` with this very layout, and freed only here.
        unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
    }
}
