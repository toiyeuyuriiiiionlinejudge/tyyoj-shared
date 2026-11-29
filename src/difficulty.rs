//! Numeric problem difficulty rating bounds, legacy star conversion, and tier helpers.

/// Default numeric difficulty rating assigned to newly created problems.
pub const DEFAULT_DIFFICULTY_RATING: i32 = 800;

/// Minimum allowed numeric difficulty rating.
pub const MIN_DIFFICULTY_RATING: i32 = 0;

/// Maximum allowed numeric difficulty rating.
pub const MAX_DIFFICULTY_RATING: i32 = 4000;

/// Canonical ordered problem difficulty brackets returned in user profile statistics.
pub const DIFFICULTY_BRACKETS: &[&str] = &[
    "<1000",
    "1000-1199",
    "1200-1399",
    "1400-1599",
    "1600-1899",
    "1900-2099",
    "2100-2399",
    "2400+",
];

/// Converts a legacy `1..=5` star rating into its canonical numeric rating.
///
/// # Arguments
/// * `stars` - Legacy star difficulty value (`1..=5`).
///
/// # Returns
/// `Some(rating)` (`800`, `1200`, `1600`, `2000`, or `2400`) when valid, else `None`.
pub fn legacy_stars_to_rating(stars: i16) -> Option<i32> {
    match stars {
        1 => Some(800),
        2 => Some(1200),
        3 => Some(1600),
        4 => Some(2000),
        5 => Some(2400),
        _ => None,
    }
}

/// Validates that `rating` lies within `[0, 4000]`.
///
/// # Errors
/// Returns a descriptive static error string if `rating` is out of bounds.
pub fn validate_difficulty_rating(rating: i32) -> Result<i32, &'static str> {
    if !(MIN_DIFFICULTY_RATING..=MAX_DIFFICULTY_RATING).contains(&rating) {
        return Err("Difficulty rating must be an integer between 0 and 4000.");
    }
    Ok(rating)
}

/// Maps a numeric difficulty rating to its standard competitive programming tier key.
pub fn difficulty_tier(rating: i32) -> &'static str {
    match rating {
        ..=1199 => "newbie",
        1200..=1399 => "pupil",
        1400..=1599 => "specialist",
        1600..=1899 => "expert",
        1900..=2099 => "candidate_master",
        2100..=2399 => "master",
        _ => "grandmaster",
    }
}

/// Maps a numeric difficulty rating to one of the 8 canonical profile histogram brackets.
pub fn difficulty_bracket_label(rating: i32) -> &'static str {
    match rating {
        ..=999 => "<1000",
        1000..=1199 => "1000-1199",
        1200..=1399 => "1200-1399",
        1400..=1599 => "1400-1599",
        1600..=1899 => "1600-1899",
        1900..=2099 => "1900-2099",
        2100..=2399 => "2100-2399",
        _ => "2400+",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legacy_star_conversion() {
        assert_eq!(legacy_stars_to_rating(1), Some(800));
        assert_eq!(legacy_stars_to_rating(2), Some(1200));
        assert_eq!(legacy_stars_to_rating(3), Some(1600));
        assert_eq!(legacy_stars_to_rating(4), Some(2000));
        assert_eq!(legacy_stars_to_rating(5), Some(2400));
        assert_eq!(legacy_stars_to_rating(0), None);
        assert_eq!(legacy_stars_to_rating(6), None);
    }

    #[test]
    fn test_validate_difficulty_rating_bounds() {
        assert_eq!(validate_difficulty_rating(0), Ok(0));
        assert_eq!(validate_difficulty_rating(800), Ok(800));
        assert_eq!(validate_difficulty_rating(4000), Ok(4000));
        assert!(validate_difficulty_rating(-1).is_err());
        assert!(validate_difficulty_rating(4001).is_err());
    }

    #[test]
    fn test_difficulty_tier_and_brackets() {
        assert_eq!(difficulty_tier(800), "newbie");
        assert_eq!(difficulty_tier(1200), "pupil");
        assert_eq!(difficulty_tier(1500), "specialist");
        assert_eq!(difficulty_tier(1800), "expert");
        assert_eq!(difficulty_tier(2000), "candidate_master");
        assert_eq!(difficulty_tier(2200), "master");
        assert_eq!(difficulty_tier(2600), "grandmaster");

        assert_eq!(difficulty_bracket_label(800), "<1000");
        assert_eq!(difficulty_bracket_label(1100), "1000-1199");
        assert_eq!(difficulty_bracket_label(1300), "1200-1399");
        assert_eq!(difficulty_bracket_label(1500), "1400-1599");
        assert_eq!(difficulty_bracket_label(1700), "1600-1899");
        assert_eq!(difficulty_bracket_label(2000), "1900-2099");
        assert_eq!(difficulty_bracket_label(2300), "2100-2399");
        assert_eq!(difficulty_bracket_label(2400), "2400+");
    }
}
