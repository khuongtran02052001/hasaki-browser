// Local server used to verify the exact HTTP runner on Linux.
use gio::measure::server;
use std::io::{self, Write};
use std::net::TcpListener;
fn main() -> io::Result<()> {
    let socket = TcpListener::bind("127.0.0.1:0")?;
    let port = socket.local_addr()?.port();
    let meter = server::start(socket, "/repeat".into())?;
    println!("http://127.0.0.1:{port}/repeat");
    io::stdout().flush()?;
    for line in io::stdin().lines() {
        if line? == "end" {
            break;
        }
        let (a, b) = meter.count();
        println!("{a} {b}");
        io::stdout().flush()?;
    }
    Ok(())
}
