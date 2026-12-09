//! The program's log: on stderr, and for the engine in a file that starts
//! again once it has grown.

use std::path::PathBuf;

/// The log, on stderr unless not `to_stderr`, and for the engine in `file`
/// too, which starts again past [`LOG_MOST`], the one before kept beside
/// it.
pub fn start(file: Option<PathBuf>, to_stderr: bool) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::{EnvFilter, fmt};
    let filter = EnvFilter::try_from_env("BANDA_LOG").unwrap_or_else(|_| DEFAULT.into());
    let kept = file.and_then(|path| match Rolling::open(path.clone()) {
        Ok(log) => Some(
            fmt::layer()
                .with_ansi(false)
                .with_writer(std::sync::Mutex::new(log)),
        ),
        Err(error) => {
            eprintln!("banda: {}: {error}", path.display());
            None
        }
    });
    let stderr = to_stderr.then(|| fmt::layer().with_writer(std::io::stderr));
    tracing_subscriber::registry()
        .with(filter)
        .with(stderr)
        .with(kept)
        .init();
}

/// What the log says unless `BANDA_LOG` says otherwise: `info`, and
/// iroh's own events of each connection and path by host key (opened,
/// selected, abandoned, closed), a line each, so a link through a relay
/// that drops says which road it lost.
const DEFAULT: &str = "info,iroh::_events=debug";

/// The most a log grows to before it starts again.
const LOG_MOST: u64 = 4 << 20;

/// A log file for this user alone that, past [`LOG_MOST`], is kept as
/// `<name>.1.log` and starts again, as it opens and while it runs.
struct Rolling {
    path: PathBuf,
    file: std::fs::File,
    size: u64,
}

impl Rolling {
    fn open(path: PathBuf) -> std::io::Result<Rolling> {
        let file = banda_problems::append_private(&path)?;
        let size = file.metadata()?.len();
        let mut log = Rolling { path, file, size };
        if log.size > LOG_MOST {
            log.roll()?;
        }
        Ok(log)
    }

    fn roll(&mut self) -> std::io::Result<()> {
        banda_kernel::host::rename(&self.path, &self.path.with_extension("1.log"))?;
        self.file = banda_problems::append_private(&self.path)?;
        self.size = 0;
        Ok(())
    }
}

impl std::io::Write for Rolling {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.size > LOG_MOST {
            self.roll()?;
        }
        let written = self.file.write(bytes)?;
        self.size += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}
