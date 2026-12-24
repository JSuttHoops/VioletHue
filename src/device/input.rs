//! Poll the VioletOS event device on the UI thread so a quiet page does
//! not need a second worker, stack or delivery queue for touch input.
//! The ABI is a stream of 24-byte little-endian records (runtime/open/abi.rs).
use engine::violet::device::Event;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::os::unix::{fs::OpenOptionsExt, io::AsRawFd};

const RECORD: usize = 24;
const BATCH: usize = 64;

pub struct Input {
    file: File,
    buffer: [u8; RECORD * BATCH],
}

impl Input {
    pub fn open() -> io::Result<Self> {
        Ok(Self {
            file: File::options()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open("/dev/violet/events")?,
            buffer: [0; RECORD * BATCH],
        })
    }

    pub fn events(&mut self, timeout_ms: u64) -> io::Result<impl Iterator<Item = Event> + '_> {
        let mut fd = libc::pollfd {
            fd: self.file.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout = i32::try_from(timeout_ms).unwrap_or(i32::MAX);
        // SAFETY: fd is one writable pollfd, and self.file stays open throughout.
        let ready = unsafe { libc::poll(&mut fd, 1, timeout) };
        let bytes = if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != ErrorKind::Interrupted {
                return Err(error);
            }
            0
        } else if ready == 0 {
            0
        } else if fd.revents & libc::POLLIN == 0 {
            return Err(io::Error::new(
                ErrorKind::BrokenPipe,
                "Violet input disconnected",
            ));
        } else {
            match self.file.read(&mut self.buffer) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => n,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => 0,
                Err(e) => return Err(e),
            }
        };
        let (records, tail) = self.buffer[..bytes].as_chunks::<RECORD>();
        if !tail.is_empty() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "Incomplete Violet input event",
            ));
        }
        Ok(records.iter().map(decode))
    }
}

fn decode(raw: &[u8; RECORD]) -> Event {
    Event {
        t_us: u64::from_le_bytes(raw[0..8].try_into().unwrap()),
        kind: u16::from_le_bytes(raw[8..10].try_into().unwrap()),
        code: u16::from_le_bytes(raw[10..12].try_into().unwrap()),
        x: i32::from_le_bytes(raw[12..16].try_into().unwrap()),
        y: i32::from_le_bytes(raw[16..20].try_into().unwrap()),
        value: i32::from_le_bytes(raw[20..24].try_into().unwrap()),
    }
}
