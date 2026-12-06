use taskmanager::backup::zip;
#[test]
fn zip_is_strict() {
    let f = zip::write("tasks.vault", b"hello world");
    assert_eq!(zip::read(&f, "tasks.vault", 100).unwrap(), b"hello world");
    for i in 0..f.len() {
        let mut x = f.clone();
        x[i] ^= 1;
        assert!(zip::read(&x, "tasks.vault", 100).is_err());
    }
    for n in 0..f.len() {
        assert!(zip::read(&f[..n], "tasks.vault", 100).is_err());
    }
}
