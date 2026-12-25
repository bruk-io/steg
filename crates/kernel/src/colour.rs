//! Picking a new session's colour.

use steg_sdk::Colour;

/// Picks the colour a new session should take.
///
/// The first, in their fixed order (`Colour::ALL`), of the colours the fewest
/// sessions have: one no session has while there is one (R26), and after that
/// each of the five in turn, and so on round (R109).
pub(crate) fn next_colour(in_use: impl IntoIterator<Item = Colour>) -> Colour {
    let in_use: Vec<Colour> = in_use.into_iter().collect();
    Colour::ALL
        .into_iter()
        .min_by_key(|colour| in_use.iter().filter(|used| *used == colour).count())
        .unwrap_or(Colour::ALL[0])
}

#[cfg(test)]
mod tests {
    use super::next_colour;
    use steg_sdk::Colour;

    #[test]
    fn no_colours_in_use_gives_the_first() {
        assert_eq!(next_colour([]), Colour::Violet);
    }

    #[test]
    fn skips_colours_already_in_use() {
        assert_eq!(next_colour([Colour::Violet, Colour::Pink]), Colour::Orange);
    }

    #[test]
    fn wraps_to_the_first_colour_when_all_five_are_in_use() {
        assert_eq!(
            next_colour([
                Colour::Violet,
                Colour::Pink,
                Colour::Orange,
                Colour::Blue,
                Colour::Green,
            ]),
            Colour::Violet
        );
    }

    #[test]
    fn sessions_past_the_fifth_take_the_five_in_turn_and_so_on_round() {
        let mut in_use = Vec::new();
        for _ in 0..12 {
            in_use.push(next_colour(in_use.iter().copied()));
        }
        let round = Colour::ALL.into_iter().cycle().take(12);
        assert_eq!(in_use, round.collect::<Vec<_>>());
    }

    #[test]
    fn a_colour_given_up_in_the_second_round_is_the_next_one_taken() {
        // Seven sessions, of which the one that was the only orange has closed.
        assert_eq!(
            next_colour([
                Colour::Violet,
                Colour::Pink,
                Colour::Blue,
                Colour::Green,
                Colour::Violet,
                Colour::Pink,
            ]),
            Colour::Orange
        );
    }
}
