use super::*;

#[test]
fn the_uri_is_reencoded_and_holds_no_quote() {
    assert_eq!(path_uri("/home/user/it's a #1 100%/Été.txt"), "file:///home/user/it%27s%20a%20%231%20100%25/%C3%89t%C3%A9.txt");
    assert_eq!(path_uri("/home/user/a-b_c.d~e/f"), "file:///home/user/a-b_c.d~e/f", "the unreserved set stays");
}
