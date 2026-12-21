fn main() {
    // Only the desktop binary has a UI; default builds skip the Slint compiler.
    #[cfg(feature = "desktop")]
    slint_build::compile("src/bin/meo-edge-desktop/ui/app.slint").expect("compile Slint UI");
}
