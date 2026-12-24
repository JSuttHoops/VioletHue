// Included in style so relative units and custom properties use the SDK cascade.
fn length(v: &str, em: f32, basis: f32) -> Option<f32> {
    let v = v.trim();
    if !v.ends_with(')') {
        for unit in ["svh", "lvh", "dvh", "svw", "lvw", "dvw", "vmin", "vmax"] {
            if let Some(n) = v.strip_suffix(unit) {
                let basis = if unit.ends_with('h') || unit == "vmax" {
                    VIEWPORT_CSS_HEIGHT
                } else {
                    VIEWPORT_CSS_WIDTH
                };
                let value = n.parse::<f32>().ok()? * basis * SCALE / 100.;
                return value.is_finite().then_some(value);
            }
        }
        return stock_length(v, em, basis).filter(|x| x.is_finite());
    }
    // Limit nesting, including calc() calling back into length().
    if v.matches('(').take(9).count() > 8 {
        return None;
    }
    let (kind, rest) = v.split_once('(')?;
    if kind == "calc"
        && let Some(expr) = rest.strip_suffix(')')
        && let Some((a, b)) = expr.split_once('*')
    {
        let a = a.trim();
        let b = b.trim();
        let result = if let Ok(k) = a.parse::<f32>() {
            k * length(b, em, basis)?
        } else {
            length(a, em, basis)? * b.parse::<f32>().ok()?
        };
        return result.is_finite().then_some(result);
    }
    if !matches!(kind, "min" | "max" | "clamp") {
        return stock_length(v, em, basis).filter(|x| x.is_finite());
    }
    let args = split_top_level(rest.strip_suffix(')')?, ',');
    let mut values = args.into_iter().map(|v| length(v, em, basis));
    let first = values.next()??;
    match kind {
        "min" => values.try_fold(first, |a, b| Some(a.min(b?))),
        "max" => values.try_fold(first, |a, b| Some(a.max(b?))),
        _ => {
            let value = values.next()??;
            let high = values.next()??;
            values
                .next()
                .is_none()
                .then_some(value.min(high).max(first))
        }
    }
}

fn media_branch_applies(q: &str, dark: bool) -> bool {
    let positive = q.strip_prefix("not ").unwrap_or(q);
    let matches = stock_media_branch(positive, dark)
        && positive.split('(').skip(1).all(|part| {
            let Some((condition, _)) = part.split_once(')') else {
                return false;
            };
            let test: String = condition.chars().filter(|c| !c.is_whitespace()).collect();
            let px = |s: &str| length(s, BASE, 0.).map(|v| v / SCALE);
            if let Some((prop, val)) = test.split_once(':') {
                return match prop {
                    "orientation" => val == "portrait",
                    "pointer" | "any-pointer" => val == "coarse",
                    "hover" | "any-hover" => val == "none",
                    "height" => px(val) == Some(VIEWPORT_CSS_HEIGHT),
                    "width" => px(val) == Some(VIEWPORT_CSS_WIDTH),
                    "min-height" => px(val).is_some_and(|v| v <= VIEWPORT_CSS_HEIGHT),
                    "max-height" => px(val).is_some_and(|v| v >= VIEWPORT_CSS_HEIGHT),
                    _ => true,
                };
            }
            if matches!(test.as_str(), "hover" | "any-hover") {
                return false;
            }
            if !(test.contains("width") || test.contains("height")) {
                return true;
            }
            let dimension = |s: &str| match s {
                "width" => Some(VIEWPORT_CSS_WIDTH),
                "height" => Some(VIEWPORT_CSS_HEIGHT),
                _ => px(s),
            };
            let mut rest = test.as_str();
            while let Some(i) = rest.find(['<', '>', '=']) {
                let (left, tail) = rest.split_at(i);
                let right = tail.trim_start_matches(['<', '>', '=']);
                let op = &tail[..tail.len() - right.len()];
                let Some(a) = dimension(left) else {
                    return false;
                };
                let Some(b) = dimension(right.split(['<', '>', '=']).next().unwrap_or("")) else {
                    return false;
                };
                if !match op {
                    "<" => a < b,
                    ">" => a > b,
                    "<=" => a <= b,
                    ">=" => a >= b,
                    "=" => a == b,
                    _ => false,
                } {
                    return false;
                }
                rest = right;
            }
            true
        });
    matches == (q == positive)
}

#[test]
fn portrait_touch_queries_and_fluid_type() {
    assert!(media_applies(
        "screen and (20rem <= width < 42rem) and (orientation: portrait)"
    ));
    assert!(media_applies(
        "(pointer:coarse) and (hover:none) and (max-height:700px)"
    ));
    assert!(!media_applies(
        "(width >= 768px), (orientation: landscape), (hover:hover)"
    ));
    assert!(media_applies("not screen and (min-width: 800px)"));
    assert_eq!(length("clamp(16px, 5vw, 24px)", BASE, 720.), Some(36.));
    assert_eq!(length("min(100%, max(50vw, 40px))", BASE, 720.), Some(360.));
}
