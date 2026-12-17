#!/bin/sh
# Checks the site before it is published, every page of it: every local link
# is relative and resolves, its #fragment included (an id of the page it names);
# a link into the reader (docs.html?p=PAGE#heading) names a page of the manifest
# in docs.js and a heading of that doc; every manifest page exists in the docs;
# no resource comes from another host; no inline script (scripts come from the
# site only, and a JS file names no host but the repository's); every image has
# alt, width and height; every page has its language, a title and one h1; the
# footers and the reader's noscript link carry the VERSION of docs.js; and the
# whole stays within its size budget.
# The docs are read as they are at the tag v$VERSION (what the reader fetches),
# out of this repository's git; SITE_DOCS_DIR=<dir> (or the second argument)
# reads a folder instead.
# Usage: sh site/check.sh [dir] [docs]   (default: site, and docs at the tag).
# Exit 1 on any fault.
# POSIX sh with grep, sed, find, wc: CI's policy job installs nothing else.
# Attributes are read in double quotes only, as the page writes them.

dir=${1:-site}
dir=${dir%/}
docs=${2:-$SITE_DOCS_DIR}
faults=0

fault() {
	printf '%s\n' "$1"
	faults=$((faults + 1))
}

# The version first: the docs are those of its tag.
version=$(sed -n 's/^export const VERSION = "\([^"]*\)";.*/\1/p' "$dir/docs.js" 2>/dev/null)
if [ -z "$docs" ]; then
	tmp=$(mktemp -d) || exit 1
	trap 'rm -rf "$tmp"' EXIT
	trap 'exit 130' INT TERM
	here=$(dirname "$0")/..
	if [ -n "$version" ] && git -C "$here" archive "v$version" docs 2>/dev/null | tar -x -C "$tmp" 2>/dev/null; then
		docs=$tmp/docs
	else
		printf '%s\n' "no tag v$version in this checkout: fetch the tags (git fetch --tags)"
		exit 1
	fi
fi

# Budgets, in bytes.
text_budget=$((240 * 1024))       # everything but images/ (marked and the JS files included)
image_budget=$((400 * 1024))      # each image
images_budget=$((2560 * 1024))    # images/ in all

# One reference: refuse absolute paths, refuse another host's resource (only
# a link a visitor follows, <a href>, may leave the site), refuse a path that
# climbs out of the site (only the site's folder is published), resolve the
# rest against the referring file's folder.
check_ref() {
	file=$1 kind=$2 ref=$3
	case $ref in
	'#'*)
		has_id "$file" "${ref#\#}" || fault "$file: no id for $ref"
		return
		;;
	mailto:* | data:*) return ;;
	docs.html\?p=*) check_doc_ref "$file" "${ref#docs.html?p=}"; return ;;
	http://* | https://*)
		[ "$kind" = nav ] || fault "$file: external resource: $ref"
		return
		;;
	/*) fault "$file: absolute link: $ref"; return ;;
	esac
	path=${ref%%#*}
	path=${path%%\?*}
	[ -n "$path" ] || return
	case /$path/ in
	*/../*) fault "$file: leaves the site: $path"; return ;;
	esac
	base=$(dirname "$file")
	if [ ! -e "$base/$path" ]; then
		fault "$file: missing: $path"
		return
	fi
	case $ref in
	*'#'*) has_id "$base/$path" "${ref#*#}" || fault "$file: no id for $ref" ;;
	esac
}

# A link into the doc reader, `docs.html?p=<page>[#<heading>]`: the page is one
# of the manifest and the heading is a heading of that page in the docs. The
# slug is reader.js's (ASCII only: the docs' headings are; h1 to h4, which get
# ids), a repeated heading gets -1, -2... in order: the match is exact.
check_doc_ref() {
	file=$1 target=$2
	page=${target%%#*}
	if ! grep -qF "path: \"$page\"" "$dir/docs.js"; then
		fault "$file: not in the manifest: $page"
		return
	fi
	case $target in *'#'*) ;; *) return ;; esac
	want=${target#*#}
	slugs=$(sed -n '/^```/,/^```/!p' "$docs/$page" | grep '^#\{1,4\} ' |
		sed 's/^#*  *//; s/  *$//; s/\[\([^]]*\)\]([^)]*)/\1/g; s/`//g' |
		tr 'A-Z' 'a-z' | tr -cd 'a-z0-9 _\n-' | tr ' ' '-' |
		awk '{ n = seen[$0]++; print (n ? $0 "-" n : $0) }')
	printf '%s\n' "$slugs" | grep -qxF -e "$want" || fault "$file: no heading for $target"
}

# Whether the page `$1` has an element with the id `$2`.
has_id() {
	grep -q " id=\"$2\"" "$1"
}

for f in $(find "$dir" -type f -name '*.html'); do
	flat=$(tr '\n\t' '  ' <"$f")
	if printf '%s' "$flat" | grep -qi '<[a-z][^>]* on[a-z]*='; then
		fault "$f: inline script: event handler"
	fi
	printf '%s' "$flat" | grep -q '<html lang="en">' || fault "$f: no <html lang=\"en\">"
	printf '%s' "$flat" | grep -q '<title>[^<][^<]*</title>' || fault "$f: no title"
	h1=$(printf '%s' "$flat" | grep -o '<h1[ >]' | wc -l | tr -d ' ')
	[ "$h1" -eq 1 ] || fault "$f: $h1 h1 (one wanted)"
	# Every tag, read in this shell (a here-document, not a pipe) so that
	# fault() counts.
	tags=$(printf '%s' "$flat" | grep -o '<[a-zA-Z][^>]*>')
	while IFS= read -r tag; do
		name=${tag#<}
		name=${name%%[ >]*}
		case $name in
		[Ss][Cc][Rr][Ii][Pp][Tt])
			case $tag in
			*" src=\""*) ;;
			*) fault "$f: inline script" ;;
			esac
			;;
		esac
		if [ "$name" = img ]; then
			for attr in alt width height; do
				case $tag in
				*" $attr=\""*) ;;
				*) fault "$f: img without alt/width/height: $tag"; break ;;
				esac
			done
		fi
		for attr in href src; do
			ref=$(printf '%s' "$tag" | grep -o " $attr=\"[^\"]*\"" | sed "s/^ $attr=\"//; s/\"\$//")
			[ -n "$ref" ] || continue
			kind=resource
			[ "$name" = a ] && [ "$attr" = href ] && kind=nav
			check_ref "$f" "$kind" "$ref"
		done
	done <<TAGS
$tags
TAGS
done

for f in $(find "$dir" -type f -name '*.css'); do
	for ref in $(grep -o 'url([^)]*)' "$f" | sed "s/^url(//; s/)\$//; s/^[\"']//; s/[\"']\$//"); do
		check_ref "$f" url "$ref"
	done
done

# A JS file of the site (the vendored library apart) names no host but the
# repository's: raw files and the blob links of GitHub, any case; a
# protocol-relative URL (a quote, then //) is another host.
for f in $(find "$dir" -type f \( -name '*.js' -o -name '*.mjs' \) ! -path "$dir/vendor/*"); do
	for url in $(grep -oiE "(https?:|[\"'\`])//[^\"'\` )]+" "$f"); do
		lower=$(printf '%s' "$url" | tr 'A-Z' 'a-z')
		case $lower in
		https://raw.githubusercontent.com/mornepousse/alpheus/* | https://github.com/mornepousse/alpheus/*) ;;
		*) fault "$f: other host: $url" ;;
		esac
	done
done

# Every page of the docs manifest exists in the docs.
for path in $(grep -o 'path: "[^"]*"' "$dir/docs.js" 2>/dev/null | sed 's/^path: "//; s/"$//'); do
	[ -f "$docs/$path" ] || fault "manifest: missing: $path"
done

# One version for the whole site: VERSION in docs.js, the footer link of every
# page (releases/tag/vX, text X) and the <noscript> link of docs.html (tree/vX).
[ -n "$version" ] || fault "$dir/docs.js: no VERSION"
for f in "$dir"/*.html; do
	footer=$(sed -n '/<footer>/,/<\/footer>/p' "$f")
	[ "$(printf '%s\n' "$footer" | grep -o 'releases/tag/' | wc -l | tr -d ' ')" -eq 1 ] &&
		printf '%s\n' "$footer" |
		grep -qF "href=\"https://github.com/mornepousse/alpheus/releases/tag/v$version\">$version</a>" ||
		fault "$f: footer version is not $version (one release link, the right one)"
done
if [ -f "$dir/docs.html" ]; then
	grep -qF "href=\"https://github.com/mornepousse/alpheus/tree/v$version/docs\">docs at v$version</a>" "$dir/docs.html" ||
		fault "$dir/docs.html: noscript version: the link is not tree/v$version"
fi

size() { wc -c <"$1" | tr -d ' '; }

text=0
for f in $(find "$dir" -type f ! -path "$dir/images/*"); do
	text=$((text + $(size "$f")))
done
[ "$text" -le "$text_budget" ] || fault "$dir: over budget: $((text / 1024)) KB without images (max $((text_budget / 1024)))"

images=0
if [ -d "$dir/images" ]; then
	for f in $(find "$dir/images" -type f); do
		s=$(size "$f")
		images=$((images + s))
		[ "$s" -le "$image_budget" ] || fault "$f: over budget: $((s / 1024)) KB (max $((image_budget / 1024)))"
	done
fi
[ "$images" -le "$images_budget" ] || fault "$dir/images: over budget: $((images / 1024)) KB (max $((images_budget / 1024)))"

if [ "$faults" -gt 0 ]; then
	exit 1
fi
echo "site: ok ($((text / 1024)) KB without images, $((images / 1024)) KB images)"
