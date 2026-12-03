use super::case_collisions;

#[test]
fn case_collisions_pair_files_and_files_with_directories() {
    assert_eq!(
        case_collisions(&["README.md", "Readme.md", "src/lib.rs"]),
        [("Readme.md", "README.md")]
    );
    // A file and a directory another path is inside are one name too.
    assert_eq!(case_collisions(&["A", "a/child.txt"]), [("a/child.txt", "A")]);
    assert_eq!(case_collisions(&["Guide/one.txt", "guide/two.txt"]), Vec::<(&str, &str)>::new());
    assert_eq!(case_collisions(&["one", "two/three"]), Vec::<(&str, &str)>::new());
}
