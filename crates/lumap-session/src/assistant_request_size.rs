//! How large one request to Claude may be, so that even its worst case fits what is left to
//! spend.
//!
//! The budget is checked before each request, but a request's own cost is only known after
//! it: a hand-over on the full model may write up to `MAX_TOKENS` of output, dollars past a
//! limit that had a tenth of a cent left. So before sending, the most the request could cost is
//! worked out: its input counted high (three characters to a token, priced as a prompt-cache
//! write, the dearest way input is billed, and each picture by its size) plus `max_tokens` of
//! output, at the model's prices from [`model_price_for_prompt`]. `max_tokens` is lowered until
//! that worst case fits; when even [`SMALLEST_ANSWER_TOKENS`] does not, nothing is sent.

use super::assistant_loop::TurnMessage;
use super::assistant_prices::model_price_for_prompt;
use serde_json::Value;

/// Characters per token assumed for the worst case: fewer than the usual four, so the input is
/// counted high (JSON and code run nearer three).
const WORST_CHARS_PER_TOKEN: usize = 3;

/// Pixels per token a picture is billed at (width times height over 750).
const PIXELS_PER_TOKEN: u64 = 750;

/// The fewest output tokens worth asking for: room for a short answer, or one tool call with a
/// little thinking before it. A run that cannot afford this many is not sent at all. A run
/// whose own ceiling is lower (a companion's 400) needs only that.
pub const SMALLEST_ANSWER_TOKENS: u32 = 1024;

/// The input tokens `chars` characters of text could come to, counted high.
#[must_use]
pub fn tokens_of_chars(chars: usize) -> u64 {
    chars.div_ceil(WORST_CHARS_PER_TOKEN) as u64
}

/// The input tokens a request with `system`, `messages` and `tools` could come to, counted
/// high: its text and JSON by characters, its pictures by their size (never by their Base64).
#[must_use]
pub fn input_tokens(system: &str, messages: &[TurnMessage], tools: &[Value]) -> u64 {
    let mut chars = system.len() + tools.iter().map(json_len).sum::<usize>();
    let mut pictures = 0u64;
    for m in messages {
        chars += m.role.len() + m.tool_use_id.as_ref().map_or(0, String::len);
        if m.raw_blocks.is_empty() {
            chars += m.content.len() + m.tool_calls.iter().map(json_len).sum::<usize>();
        } else {
            // What an assistant message sends back: its blocks exactly as they came.
            chars += m.raw_blocks.iter().map(json_len).sum::<usize>();
        }
        for a in &m.attachments {
            pictures += (u64::from(a.width) * u64::from(a.height)).div_ceil(PIXELS_PER_TOKEN);
        }
    }
    tokens_of_chars(chars).saturating_add(pictures)
}

/// The most `input_tokens` of input could cost on `model`, in US dollars.
#[must_use]
pub fn worst_input_usd(model: &str, input_tokens: u64) -> f64 {
    // Every input token written to the cache: the dearest way input is billed.
    input_tokens as f64 * model_price_for_prompt(model, input_tokens).cache_write / 1_000_000.0
}

/// The `max_tokens` a request on `model` with `input_tokens` of input may ask for so its worst
/// case costs no more than `left_usd`: `configured` when that fits, less when it does not.
/// `None` when not even the smallest useful answer (the lower of `configured` and
/// [`SMALLEST_ANSWER_TOKENS`]) fits: the request is not to be sent.
#[must_use]
pub fn sized_max_tokens(
    model: &str,
    configured: u32,
    input_tokens: u64,
    left_usd: f64,
) -> Option<u32> {
    let floor = configured.min(SMALLEST_ANSWER_TOKENS);
    let room = left_usd - worst_input_usd(model, input_tokens);
    if room.is_nan() || room <= 0.0 {
        return None;
    }
    let out_per_m = model_price_for_prompt(model, input_tokens).output;
    let affordable = (room * 1_000_000.0 / out_per_m).floor();
    let chosen = if affordable >= f64::from(configured) {
        configured
    } else {
        // Below `configured`, which is a u32, so it fits.
        affordable as u32
    };
    (chosen >= floor).then_some(chosen)
}

/// What is said when what is left of a run's budget cannot pay for even a short answer.
#[must_use]
pub fn too_little_sentence(left_usd: f64) -> String {
    format!(
        "Only ${:.4} is left to spend, which is not enough for even a short answer, so I did \
         not ask Claude.",
        left_usd.max(0.0)
    )
}

/// The length of `v` as JSON, for anything the request sends as JSON.
fn json_len<T: serde::Serialize>(v: &T) -> usize {
    serde_json::to_string(v).map_or(0, |s| s.len())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_case_of_a_sized_request_fits_what_is_left() {
        // Opus 5.5: $4 in, $20 out a million. A tenth of a cent left cannot pay for a short
        // answer, whatever the input.
        assert_eq!(sized_max_tokens("claude-opus-5-5", 64_000, 0, 0.001), None);
        // Five cents left and 2 000 input tokens: input at most 2 000 x 4 x 1.25 / 1e6 = $0.01,
        // so $0.04 of output, 2 000 tokens.
        let sized = sized_max_tokens("claude-opus-5-5", 64_000, 2_000, 0.05).unwrap();
        assert!((1_999..=2_000).contains(&sized), "{sized}");
        let worst = worst_input_usd("claude-opus-5-5", 2_000) + f64::from(sized) * 20.0 / 1e6;
        assert!(worst <= 0.05 + 1e-12, "{worst}");
        // Plenty left: the configured ceiling stands.
        assert_eq!(
            sized_max_tokens("claude-opus-5-5", 64_000, 2_000, 10.0),
            Some(64_000)
        );
        // A companion's 400 on Haiku 5.5 needs $0.0002 of output.
        assert_eq!(
            sized_max_tokens("claude-haiku-5-5", 400, 100, 0.001),
            Some(400)
        );
        assert_eq!(sized_max_tokens("claude-haiku-5-5", 400, 100, 0.0001), None);
        assert_eq!(
            sized_max_tokens("claude-opus-5-5", 64_000, 0, f64::NAN),
            None
        );
    }

    #[test]
    fn input_is_counted_high_and_pictures_by_their_size() {
        let mut m = TurnMessage::user(&"x".repeat(300));
        m.attachments
            .push(super::super::assistant_loop::ImageAttachment {
                media_type: "image/png".into(),
                base64_data: "A".repeat(1_000_000),
                width: 1500,
                height: 1000,
            });
        let tokens = input_tokens(&"s".repeat(30), &[m], &[]);
        // 30 + 300 + 4 ("user") characters, a third of that, and 2 000 for the picture.
        assert_eq!(tokens, 112 + 2_000);
        assert!(too_little_sentence(-1.0).starts_with("Only $0.0000 is left"));
    }

    #[test]
    fn haiku_5_long_prompts_budget_at_the_higher_tier() {
        let short_in = worst_input_usd("claude-haiku-5-5", 100_000);
        let long_in = worst_input_usd("claude-haiku-5-5", 100_001);
        assert!((short_in - 0.0125).abs() < 1e-12, "{short_in}");
        assert!(
            (long_in - (100_001.0 * 0.625 / 1_000_000.0)).abs() < 1e-12,
            "{long_in}"
        );

        // With $0.05 left, 100k tokens fits comfortably; 100,001 tokens crosses the 5x tier.
        assert!(sized_max_tokens("claude-haiku-5-5", 4_000, 100_000, 0.05).is_some());
        assert_eq!(
            sized_max_tokens("claude-haiku-5-5", 4_000, 100_001, 0.05),
            None
        );

        // With $0.067 left, output fits under the $0.067 ceiling at the 5x tier.
        let sized = sized_max_tokens("claude-haiku-5-5", 2_000, 100_001, 0.067).unwrap();
        let worst = long_in + f64::from(sized) * 2.50 / 1_000_000.0;
        assert!(worst <= 0.067 + 1e-12, "{worst}");
    }
}
