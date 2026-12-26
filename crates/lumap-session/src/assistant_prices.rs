//! What each Claude model costs, per million tokens: uncached input, output, writing the
//! five-minute prompt cache and reading it back. The cache prices are the model's own, because
//! the cache-read share of the input price differs by model (0.025x, 0.05x or 0.1x).
//!
//! Source: <https://platform.claude.com/docs/en/about-claude/pricing>, "Model pricing", read
//! 2026-12-22 (first-party API, global routing, no batch or fast mode). Claude Haiku 5.5 is
//! priced here at its rate for prompts up to 100,000 tokens.

/// USD per million tokens for one model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPrice {
    /// Uncached input tokens.
    pub input: f64,
    /// Output tokens (thinking included).
    pub output: f64,
    /// Tokens written to the five-minute prompt cache.
    pub cache_write: f64,
    /// Tokens read back from the prompt cache (cache hits and refreshes).
    pub cache_read: f64,
}

const fn price(input: f64, output: f64, cache_write: f64, cache_read: f64) -> ModelPrice {
    ModelPrice {
        input,
        output,
        cache_write,
        cache_read,
    }
}

/// Prompt-token threshold above which Claude Haiku 5.5 moves to its long-prompt tier.
pub const HAIKU_5_LONG_PROMPT_THRESHOLD: u64 = 100_000;

/// Returns `(price, is_known)` for a Claude model id; unrecognized models return Sonnet 4.6
/// pricing with `is_known = false` so the UI clearly labels the cost as a guess.
#[must_use]
pub fn model_price_info(model: &str) -> (ModelPrice, bool) {
    let m = model.to_ascii_lowercase();
    if m.contains("fable-5-2") || m.contains("mythos-5-2") {
        (price(8.0, 40.0, 10.0, 0.20), true)
    } else if m.contains("fable-5-1") || m.contains("mythos-5-1") {
        (price(10.0, 50.0, 12.50, 0.25), true)
    } else if m.contains("fable") || m.contains("mythos") {
        (price(10.0, 50.0, 12.50, 1.0), true)
    } else if m.contains("opus-5-6") || m.contains("opus-5-5") {
        (price(4.0, 20.0, 5.0, 0.20), true)
    } else if m.contains("opus-4-1") || m.contains("opus-4-0") || m.ends_with("opus-4") {
        (price(15.0, 75.0, 18.75, 1.50), true)
    } else if m.contains("opus") {
        (price(5.0, 25.0, 6.25, 0.50), true)
    } else if m.contains("haiku-5") {
        (price(0.10, 0.50, 0.125, 0.01), true)
    } else if m.contains("haiku") {
        (price(1.0, 5.0, 1.25, 0.10), true)
    } else if m.contains("sonnet-5-6") || m.contains("sonnet-5-5") {
        (price(2.0, 10.0, 2.50, 0.10), true)
    } else if m.contains("sonnet-5") {
        (price(2.0, 10.0, 2.50, 0.20), true)
    } else if m.contains("sonnet-4") {
        (price(3.0, 15.0, 3.75, 0.30), true)
    } else {
        (price(3.0, 15.0, 3.75, 0.30), false)
    }
}

/// True when `model` matches a known Claude pricing entry (not a fallback guess).
#[must_use]
pub fn is_known_model(model: &str) -> bool {
    model_price_info(model).1
}

/// The price of a Claude model id; an unknown id is priced as Claude Sonnet 4.6.
#[must_use]
pub fn model_price(model: &str) -> ModelPrice {
    model_price_info(model).0
}

/// Price for `model` accounting for prompt-length tiers (Claude Haiku 5.5 moves to its
/// long-prompt rate above [`HAIKU_5_LONG_PROMPT_THRESHOLD`] tokens).
#[must_use]
pub fn model_price_for_prompt(model: &str, prompt_tokens: u64) -> ModelPrice {
    let m = model.to_ascii_lowercase();
    if m.contains("haiku-5") && prompt_tokens > HAIKU_5_LONG_PROMPT_THRESHOLD {
        // Long-prompt tier for Haiku 5.5 (> 100k prompt tokens).
        price(0.50, 2.50, 0.625, 0.05)
    } else {
        model_price(model)
    }
}

/// USD per million (input, output) tokens for a Claude model id (first-party API rates).
#[must_use]
pub fn price_per_million(model: &str) -> (f64, f64) {
    let p = model_price(model);
    (p.input, p.output)
}

/// Estimates USD API cost from detailed token counts (uncached input, cache write, cache read,
/// output), each at the model's own price and prompt-length tier.
#[must_use]
pub fn estimate_cost_usd_detailed(
    model: &str,
    input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let prompt_tokens = input_tokens
        .saturating_add(cache_creation_input_tokens)
        .saturating_add(cache_read_input_tokens);
    let p = model_price_for_prompt(model, prompt_tokens);
    (input_tokens as f64 * p.input
        + cache_creation_input_tokens as f64 * p.cache_write
        + cache_read_input_tokens as f64 * p.cache_read
        + output_tokens as f64 * p.output)
        / 1_000_000.0
}

/// Estimates USD API cost from token counts for Anthropic Claude models.
#[must_use]
pub fn estimate_cost_usd(model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
    estimate_cost_usd_detailed(model, input_tokens, 0, 0, output_tokens)
}

#[cfg(test)]
mod tier_and_guess_tests {
    use super::*;

    #[test]
    fn unknown_model_is_marked_as_guess_and_haiku_5_scales_past_100k() {
        assert!(is_known_model("claude-opus-5-6"));
        assert!(is_known_model("claude-sonnet-4-6"));
        assert!(is_known_model("claude-haiku-5-5"));
        assert!(!is_known_model("some-future-custom-model"));
        let (guess_price, known) = model_price_info("some-future-custom-model");
        assert!(!known);
        assert_eq!(guess_price, model_price("claude-sonnet-4-6"));

        let short = estimate_cost_usd("claude-haiku-5-5", 100_000, 0);
        let long = estimate_cost_usd("claude-haiku-5-5", 100_001, 0);
        assert!(short < 0.02, "100k short prompt cost {short}");
        assert!(long > short * 4.5, "long tier {long} vs short {short}");
    }
}

#[cfg(test)]
#[path = "assistant_prices_tests.rs"]
mod tests;
