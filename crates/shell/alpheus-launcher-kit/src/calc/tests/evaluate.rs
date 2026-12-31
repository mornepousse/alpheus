use crate::calc::answer::Answer;
use crate::calc::calc_error::CalcError;
use crate::calc::evaluate::{evaluate, looks_like_math};
use crate::calc::units;

fn ok(q: &str) -> String {
    evaluate(q).unwrap().unwrap().text
}

fn err(q: &str) -> CalcError {
    evaluate(q).unwrap().unwrap_err()
}

#[test]
fn arithmetic_and_precedence() {
    for (q, want) in [
        ("1+2*3", "7"),
        ("(1+2)*3", "9"),
        ("2^3^2", "512"),
        ("-2^2", "-4"),
        ("7/2", "3.5"),
        ("10/4*2", "5"),
        ("7 % 3", "1"),
        ("2x3", "6"),
        ("2 x 3", "6"),
        ("1_000 * 3", "3000"),
        ("1e3 + 1", "1001"),
        ("0.1+0.2", "0.3"),
        ("2^-1", "0.5"),
    ] {
        assert_eq!(ok(q), want, "{q}");
    }
}

#[test]
fn functions_and_constants() {
    for (q, want) in [
        ("sqrt(16)", "4"),
        ("cbrt(27)", "3"),
        ("abs(-3)", "3"),
        ("ln(e)", "1"),
        ("log(1000)", "3"),
        ("log2(8)", "3"),
        ("exp(0)", "1"),
        ("sin(0)", "0"),
        ("cos(pi)", "-1"),
        ("atan(1)*4", "3.14159265359"),
        ("tau/2", "3.14159265359"),
        ("round(2.5)", "3"),
        ("floor(-1.5)", "-2"),
        ("ceil(1.2)", "2"),
        ("min(3, 1, 2)", "1"),
        ("max(3,1,2)", "3"),
    ] {
        assert_eq!(ok(q), want, "{q}");
    }
}

#[test]
fn percent_of() {
    assert_eq!(ok("20% of 150"), "30");
}

#[test]
fn formatting() {
    for (q, want) in
        [("1/3", "0.333333333333"), ("2^64", "18446744073709551616"), ("2^200", "1.60693804426e60"), ("1e-12", "1e-12"), ("0-0", "0")]
    {
        assert_eq!(ok(q), want, "{q}");
    }
}

#[test]
fn bases_only_for_other_base_integers() {
    let a = evaluate("0xff + 1").unwrap().unwrap();
    assert_eq!(a, Answer { text: "256".into(), bases: Some(("0x100".into(), "0b100000000".into())) });
    assert_eq!(a.shown(), "= 256 · 0x100 · 0b100000000");
    assert_eq!(evaluate("0b1010").unwrap().unwrap().bases, Some(("0xa".into(), "0b1010".into())));
    assert_eq!(evaluate("0o17").unwrap().unwrap().bases, Some(("0xf".into(), "0b1111".into())));
    for q in ["255 + 1", "0xff / 2", "0x1 - 0x2"] {
        assert_eq!(evaluate(q).unwrap().unwrap().bases, None, "{q}");
    }
    assert_eq!(evaluate("255 + 1").unwrap().unwrap().shown(), "= 256");
}

#[test]
fn errors() {
    assert_eq!(err("1/0"), CalcError::DivisionByZero);
    assert_eq!(err("5 % 0"), CalcError::DivisionByZero);
    assert_eq!(err("2^2000"), CalcError::Overflow);
    assert_eq!(err("sqrt(-1)"), CalcError::Domain);
    assert_eq!(err("ln(0)"), CalcError::Domain);
    let nested = |n: usize| format!("{}1{}", "(".repeat(n), ")".repeat(n));
    assert_eq!(err(&nested(65)), CalcError::Nesting);
    assert_eq!(ok(&nested(64)), "1");
    assert_eq!(format!("{}", CalcError::DivisionByZero), "division by zero");
    assert_eq!(format!("{}", CalcError::Overflow), "overflow");
    assert_eq!(format!("{}", CalcError::Domain), "not a real number");
    assert_eq!(format!("{}", CalcError::Nesting), "too deeply nested");
}

#[test]
fn not_expressions() {
    for q in ["", "firefox", "1+", "(1", "2 pi", "sqrt", "min()", "sqrt(1, 2)"] {
        assert!(evaluate(q).is_none(), "{q:?}");
    }
    let long = |n: usize| format!("{}1", "1+".repeat(n));
    assert_eq!(long(128).chars().count(), 257);
    assert!(evaluate(&long(128)).is_none());
    assert_eq!(long(127).chars().count(), 255);
    assert!(evaluate(&long(127)).is_some());
}

#[test]
fn looks_like_math_accepts_expressions() {
    for q in ["1+2", "0xff", "2^10", "sqrt(2)", "20% of 150", "1e3", "5 km to mi"] {
        assert!(looks_like_math(q), "{q}");
    }
}

#[test]
fn looks_like_math_refuses_words_and_plain_numbers() {
    for q in ["e", "pi", "2048", "42", "3.5", "1_000", "firefox", "7zip", "1password", "mp3", ""] {
        assert!(!looks_like_math(q), "{q:?}");
    }
}

#[test]
fn looks_like_math_refuses_signed_and_parenthesised_plain_numbers() {
    for q in ["-5", "+5", "(5)", "-(5)", "-3.5", "( 42 )"] {
        assert!(!looks_like_math(q), "{q:?}");
    }
    for q in ["(5", "5)", "-5+1", "(5)+1"] {
        assert!(looks_like_math(q), "{q:?}");
    }
}

#[test]
fn hostile_inputs_neither_panic_nor_crawl() {
    let start = std::time::Instant::now();
    let minuses = format!("{}1", "-".repeat(255));
    assert_eq!(ok(&minuses), "-1");
    assert_eq!(err("9^9^9^9"), CalcError::Overflow);
    // i128::MAX + 1 leaves the exact range: a float, or an error, never a panic.
    let r = evaluate("170141183460469231731687303715884105727 + 1").unwrap();
    assert!(r.is_ok() || r.is_err());
    assert!(start.elapsed() < std::time::Duration::from_secs(1));
}

#[test]
fn the_remainder_is_truncated() {
    assert_eq!(ok("-7 % 3"), "-1");
    assert_eq!(ok("7 % -3"), "1");
}

#[test]
fn conversions() {
    for (q, want) in [
        ("5 km to mi", "3.10685596119 mi"),
        ("1 mi in m", "1609.344 m"),
        ("12 inch to cm", "30.48 cm"),
        ("6 ft to m", "1.8288 m"),
        ("3 ft in inch", "36 in"),
        ("1 kg to lb", "2.20462262185 lb"),
        ("16 oz to g", "453.59237 g"),
        ("100 C to F", "212 °F"),
        ("0 °C to K", "273.15 K"),
        ("-40 F to C", "-40 °C"),
        ("300 K to celsius", "26.85 °C"),
        ("1 GiB to MB", "1073.741824 MB"),
        ("1 MB to KiB", "976.5625 KiB"),
        ("1 TB to GB", "1000 GB"),
        ("90 min to h", "1.5 h"),
        ("1 day to s", "86400 s"),
        ("1500 ms to s", "1.5 s"),
        ("(2+3) km to m", "5000 m"),
        ("5 KM TO MI", "3.10685596119 mi"),
    ] {
        assert_eq!(ok(q), want, "{q}");
    }
}

#[test]
fn a_conversion_across_dimensions_is_an_error() {
    assert_eq!(err("5 km to kg"), CalcError::Units("cannot convert length to mass".into()));
    assert_eq!(err("5 B to s").to_string(), "cannot convert data size to time");
}

#[test]
fn incomplete_conversions_are_not_expressions() {
    for q in ["5 km", "5 km to", "5 parsecs to m", "5 to m", "km to m"] {
        assert!(evaluate(q).is_none(), "{q}");
    }
}

#[test]
fn a_conversion_shows_no_bases() {
    assert_eq!(evaluate("0x10 km to m").unwrap().unwrap().bases, None);
}

#[test]
fn a_failing_value_stays_its_own_error() {
    assert_eq!(err("(1/0) km to m"), CalcError::DivisionByZero);
}

#[test]
fn unit_names_match_in_any_case() {
    for name in ["KiB", "kib", "KIB", "°C", "Celsius", "MILES"] {
        assert!(units::unit(name).is_some(), "{name}");
    }
    assert!(units::unit("parsec").is_none());
}

#[test]
fn additive_and_subtractive_percentages() {
    for (q, want) in [
        ("200 + 15%", "230"),
        ("200 - 15%", "170"),
        ("100 + 10% - 10%", "99"),
        ("50 + 15%", "57.5"),
        ("(200 + 15%) * 2", "460"),
        ("max(100 + 10%, 105)", "110"),
        ("100 + 20% of 50", "110"),
        ("100 + 7 % 3", "101"),
        ("7 % -3", "1"),
    ] {
        assert_eq!(ok(q), want, "{q}");
    }
    assert!(looks_like_math("200 + 15%"));
    assert!(looks_like_math("200 - 15%"));
    assert!(evaluate("100%").is_none());
    assert!(evaluate("200 + 15% * 2").is_none());
}

#[test]
fn colour_conversions_hex_rgb_hsl() {
    let a = evaluate("#7aa2f7").unwrap().unwrap();
    assert_eq!(a, Answer { text: "rgb(122, 162, 247)".into(), bases: Some(("hsl(221, 89%, 72%)".into(), "0x7aa2f7".into())) });
    assert_eq!(a.shown(), "= rgb(122, 162, 247) · hsl(221, 89%, 72%) · 0x7aa2f7");

    let short = evaluate("#f0a").unwrap().unwrap();
    assert_eq!(short, Answer { text: "rgb(255, 0, 170)".into(), bases: Some(("hsl(320, 100%, 50%)".into(), "#ff00aa".into())) });

    let rgb = evaluate("rgb(122, 162, 247)").unwrap().unwrap();
    assert_eq!(rgb, Answer { text: "#7aa2f7".into(), bases: Some(("hsl(221, 89%, 72%)".into(), "0x7aa2f7".into())) });

    let hsl = evaluate("hsl(120, 100%, 50%)").unwrap().unwrap();
    assert_eq!(hsl, Answer { text: "#00ff00".into(), bases: Some(("rgb(0, 255, 0)".into(), "0x00ff00".into())) });

    let hsl_deg = evaluate("HSL(240deg, 100, 50)").unwrap().unwrap();
    assert_eq!(hsl_deg.text, "#0000ff");

    let grey = evaluate("#808080").unwrap().unwrap();
    assert_eq!(grey, Answer { text: "rgb(128, 128, 128)".into(), bases: Some(("hsl(0, 0%, 50%)".into(), "0x808080".into())) });

    for q in ["#fff", "#7aa2f7", "rgb(1, 2, 3)", "hsl(0, 0%, 0%)"] {
        assert!(looks_like_math(q), "{q}");
    }
    for bad in ["#", "#12", "#1234", "#12345", "#gggggg", "rgb(256, 0, 0)", "rgb(1, 2)", "hsl(361, 0%, 0%)", "hsl(0, 101%, 0%)"] {
        assert!(evaluate(bad).is_none(), "{bad}");
    }
}

#[test]
fn chmod_octal_and_symbolic_conversions() {
    let a = evaluate("chmod 755").unwrap().unwrap();
    assert_eq!(a, Answer { text: "rwxr-xr-x".into(), bases: Some(("0755".into(), "0b111101101".into())) });

    assert_eq!(ok("chmod 0644"), "rw-r--r--");
    assert_eq!(ok("chmod 4755"), "rwsr-xr-x");
    assert_eq!(ok("chmod 4644"), "rwSr--r--");
    assert_eq!(ok("chmod 2750"), "rwxr-s---");
    assert_eq!(ok("chmod 1777"), "rwxrwxrwt");
    assert_eq!(ok("chmod 1666"), "rw-rw-rwT");

    let sym = evaluate("chmod rwxr-xr-x").unwrap().unwrap();
    assert_eq!(sym, Answer { text: "0755".into(), bases: Some(("0x1ed".into(), "0b111101101".into())) });
    assert_eq!(ok("chmod -rwsr-xr-t"), "5755");
    assert_eq!(ok("chmod drwxr-x---"), "0750");

    for q in ["chmod 755", "chmod rwxr-xr-x"] {
        assert!(looks_like_math(q), "{q}");
    }
    for bad in ["chmod", "chmod 75", "chmod 888", "chmod 12345", "chmod rwxr-xr-", "chmod xrwxr-xr-x", "chmod755"] {
        assert!(evaluate(bad).is_none(), "{bad}");
    }
}

#[test]
fn ipv4_cidr_subnet_calculations() {
    let c24 = evaluate("192.168.1.0/24").unwrap().unwrap();
    assert_eq!(c24, Answer { text: "192.168.1.1 - 192.168.1.254".into(), bases: Some(("254 hosts".into(), "255.255.255.0".into())) });

    let c8 = evaluate("10.0.0.42/8").unwrap().unwrap();
    assert_eq!(c8, Answer { text: "10.0.0.1 - 10.255.255.254".into(), bases: Some(("16777214 hosts".into(), "255.0.0.0".into())) });

    let c31 = evaluate("10.0.0.1/31").unwrap().unwrap();
    assert_eq!(c31, Answer { text: "10.0.0.0 - 10.0.0.1".into(), bases: Some(("2 hosts".into(), "255.255.255.254".into())) });

    let c32 = evaluate("192.168.1.5/32").unwrap().unwrap();
    assert_eq!(c32, Answer { text: "192.168.1.5".into(), bases: Some(("1 host".into(), "255.255.255.255".into())) });

    let c0 = evaluate("0.0.0.0/0").unwrap().unwrap();
    assert_eq!(c0, Answer { text: "0.0.0.1 - 255.255.255.254".into(), bases: Some(("4294967294 hosts".into(), "0.0.0.0".into())) });

    assert!(looks_like_math("192.168.1.0/24"));
    for bad in ["192.168.1.0/33", "999.0.0.1/24", "192.168.1/24", "192.168.1.0/", "192.168.1.0/-1"] {
        assert!(evaluate(bad).is_none(), "{bad}");
    }
}
