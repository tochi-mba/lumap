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

/// The price of a Claude model id; an unknown id is priced as Claude Sonnet 4.6.
#[must_use]
pub fn model_price(model: &str) -> ModelPrice {
    let m = model.to_ascii_lowercase();
    if m.contains("fable-5-2") || m.contains("mythos-5-2") {
        price(8.0, 40.0, 10.0, 0.20)
    } else if m.contains("fable-5-1") || m.contains("mythos-5-1") {
        price(10.0, 50.0, 12.50, 0.25)
    } else if m.contains("fable") || m.contains("mythos") {
        price(10.0, 50.0, 12.50, 1.0)
    } else if m.contains("opus-5-6") || m.contains("opus-5-5") {
        price(4.0, 20.0, 5.0, 0.20)
    } else if m.contains("opus-4-1") || m.contains("opus-4-0") || m.ends_with("opus-4") {
        price(15.0, 75.0, 18.75, 1.50)
    } else if m.contains("opus") {
        price(5.0, 25.0, 6.25, 0.50)
    } else if m.contains("haiku-5") {
        price(0.10, 0.50, 0.125, 0.01)
    } else if m.contains("haiku") {
        price(1.0, 5.0, 1.25, 0.10)
    } else if m.contains("sonnet-5-6") || m.contains("sonnet-5-5") {
        price(2.0, 10.0, 2.50, 0.10)
    } else if m.contains("sonnet-5") {
        price(2.0, 10.0, 2.50, 0.20)
    } else {
        price(3.0, 15.0, 3.75, 0.30)
    }
}

/// USD per million (input, output) tokens for a Claude model id (first-party API rates).
#[must_use]
pub fn price_per_million(model: &str) -> (f64, f64) {
    let p = model_price(model);
    (p.input, p.output)
}

/// Estimates USD API cost from detailed token counts (uncached input, cache write, cache read,
/// output), each at the model's own price.
#[must_use]
pub fn estimate_cost_usd_detailed(
    model: &str,
    input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let p = model_price(model);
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
#[path = "assistant_prices_tests.rs"]
mod tests;
