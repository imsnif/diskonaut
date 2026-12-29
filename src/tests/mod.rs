pub mod cases;
pub mod fakes;

#[test]
fn missing_folder_is_rejected() {
    let folder = std::path::PathBuf::from("this-folder-does-not-exist-for-diskonaut-tests");
    let err = crate::validate_folder(folder).unwrap_err();
    assert!(err.to_string().contains("does not exist"));
}
