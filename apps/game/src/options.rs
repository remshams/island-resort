//! What the player or a developer can set on the command line
use crate::{capture::Capture, graphics::Quality, script};

pub const USAGE: &str = "Usage: island-resort [options]
  --graphics low|high   graphics quality, otherwise chosen for this computer
  --seed NUMBER         which island to show
  --size WIDTHxHEIGHT   window size, twice as many pixels on a Retina display
  --screenshot FILE     save what the window shows as PNG and quit
  --benchmark           measure the frame rate of a full resort for ten seconds and quit
  --full-resort         start in a season with many guests, which is won after one or two minutes
  --script COMMANDS     play without a person and quit, for example
                        \"wait 3; key enter; key 1; move 640 400; click; report\"";

#[derive(Debug, PartialEq)]
pub struct Options {
    pub quality: Option<Quality>,
    pub seed: u64,
    pub size: (u32, u32),
    pub capture: Option<Capture>,
    pub full_resort: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            quality: None,
            seed: 7,
            size: (1280, 800),
            capture: None,
            full_resort: false,
        }
    }
}

impl Options {
    pub fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(name) = arguments.next() {
            let mut value = || {
                arguments
                    .next()
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match name.as_str() {
                "--graphics" => options.quality = Some(quality(&value()?)?),
                "--seed" => options.seed = number(&value()?)?,
                "--size" => options.size = size(&value()?)?,
                "--screenshot" => options.set_capture(Capture::Screenshot(value()?.into()))?,
                "--benchmark" => {
                    options.set_capture(Capture::Benchmark)?;
                    options.full_resort = true;
                }
                "--full-resort" => options.full_resort = true,
                "--script" => {
                    options.set_capture(Capture::Script(script::parse(&value()?)?))?;
                }
                _ => return Err(format!("unknown option {name}")),
            }
        }
        Ok(options)
    }

    fn set_capture(&mut self, capture: Capture) -> Result<(), String> {
        match self.capture.replace(capture) {
            None => Ok(()),
            Some(_) => Err("use only one of --screenshot, --benchmark and --script".into()),
        }
    }
}

fn quality(text: &str) -> Result<Quality, String> {
    match text {
        "low" => Ok(Quality::Low),
        "high" => Ok(Quality::High),
        _ => Err(format!("{text} is not low or high")),
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("{text} is not a whole number in the allowed range"))
}

fn size(text: &str) -> Result<(u32, u32), String> {
    let (width, height) = text
        .split_once('x')
        .ok_or_else(|| format!("{text} is not a size such as 1280x800"))?;
    match (number(width)?, number(height)?) {
        (0, _) | (_, 0) => Err("the window size must not be 0".into()),
        size => Ok(size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Options, String> {
        Options::parse(text.split_whitespace().map(String::from))
    }

    #[test]
    fn no_options_give_the_defaults() {
        assert_eq!(parse(""), Ok(Options::default()));
    }

    #[test]
    fn every_option_is_read() {
        assert_eq!(
            parse("--graphics low --seed 42 --size 800x600 --screenshot a.png"),
            Ok(Options {
                quality: Some(Quality::Low),
                seed: 42,
                size: (800, 600),
                capture: Some(Capture::Screenshot("a.png".into())),
                full_resort: false,
            })
        );
        let benchmark = parse("--benchmark").unwrap();
        assert_eq!(benchmark.capture, Some(Capture::Benchmark));
        assert!(benchmark.full_resort);
        assert!(parse("--full-resort").unwrap().full_resort);
        let script = Options::parse(["--script".into(), "click".into()].into_iter());
        let commands = script::parse("click").unwrap();
        assert_eq!(script.unwrap().capture, Some(Capture::Script(commands)));
        assert_eq!(
            parse("--graphics high").unwrap().quality,
            Some(Quality::High)
        );
    }

    #[test]
    fn mistakes_name_the_problem() {
        for (text, problem) in [
            ("--seed", "--seed needs a value"),
            ("--seed x", "x is not a whole number in the allowed range"),
            ("--graphics best", "best is not low or high"),
            ("--size 800", "800 is not a size such as 1280x800"),
            ("--size 0x600", "the window size must not be 0"),
            ("--size 800x0", "the window size must not be 0"),
            ("--fast", "unknown option --fast"),
            (
                "--benchmark --screenshot a.png",
                "use only one of --screenshot, --benchmark and --script",
            ),
        ] {
            assert_eq!(parse(text), Err(problem.into()));
        }
    }
}
