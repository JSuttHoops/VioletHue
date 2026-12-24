#[cfg(violet_guest)]
mod device;

#[cfg(violet_guest)]
fn main() -> std::io::Result<()> {
    device::run()
}

#[cfg(not(violet_guest))]
fn main() {
    println!("VioletHue is a VioletOS app. See README.md for QEMU and the host tests.");
}
