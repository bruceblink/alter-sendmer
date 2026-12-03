//! Explicit window sizing for isolated desktop acceptance sessions.

/// The normal desktop window keeps the product's default size.
pub(crate) fn window_size() -> anyhow::Result<(f32, f32)> {
    let isolated = std::env::var_os("ALTER_SENDMER_PROFILE_DIR").is_some();
    if !isolated {
        return Ok((1024.0, 720.0));
    }
    let value = std::env::var_os("ALTER_SENDMER_WINDOW_SIZE");
    let value = value
        .as_ref()
        .map(|value| {
            value
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("ALTER_SENDMER_WINDOW_SIZE must be UTF-8"))
        })
        .transpose()?;
    parse_window_size(isolated, value)
}

fn parse_window_size(isolated: bool, value: Option<&str>) -> anyhow::Result<(f32, f32)> {
    let Some(value) = value.filter(|_| isolated) else {
        return Ok((1024.0, 720.0));
    };
    let dimensions = value
        .split_once('x')
        .and_then(|(width, height)| Some((width.parse::<u16>().ok()?, height.parse::<u16>().ok()?)))
        .filter(|(width, height)| (760..=3840).contains(width) && (560..=2160).contains(height));
    match dimensions {
        Some((width, height)) => Ok((f32::from(width), f32::from(height))),
        None => anyhow::bail!(
            "ALTER_SENDMER_WINDOW_SIZE must be WIDTHxHEIGHT, width 760..3840 and height 560..2160"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_window_size;

    #[test]
    fn window_override_is_bounded_and_requires_an_isolated_profile() {
        assert_eq!(
            parse_window_size(false, Some("760x560")).unwrap(),
            (1024.0, 720.0)
        );
        assert_eq!(parse_window_size(true, None).unwrap(), (1024.0, 720.0));
        assert_eq!(
            parse_window_size(true, Some("760x560")).unwrap(),
            (760.0, 560.0)
        );
        assert_eq!(
            parse_window_size(true, Some("1536x1080")).unwrap(),
            (1536.0, 1080.0)
        );
        for value in [
            "759x560",
            "760x559",
            "3841x720",
            "1024x2161",
            "760",
            "-1x720",
            "NaNx720",
        ] {
            assert!(parse_window_size(true, Some(value)).is_err(), "{value}");
        }
    }
}
