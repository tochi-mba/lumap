use super::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn every_model_has_its_own_cache_prices_from_the_pricing_page() {
    // (model id, input, output, 5-minute cache write, cache read) per million tokens.
    let table = [
        ("claude-fable-5-2", 8.0, 40.0, 10.0, 0.20),
        ("claude-mythos-5-2", 8.0, 40.0, 10.0, 0.20),
        ("claude-fable-5-1", 10.0, 50.0, 12.50, 0.25),
        ("claude-fable-5", 10.0, 50.0, 12.50, 1.0),
        ("claude-opus-5-6", 4.0, 20.0, 5.0, 0.20),
        ("claude-opus-5-5", 4.0, 20.0, 5.0, 0.20),
        ("claude-opus-5", 5.0, 25.0, 6.25, 0.50),
        ("claude-opus-4-8", 5.0, 25.0, 6.25, 0.50),
        ("claude-opus-4-1", 15.0, 75.0, 18.75, 1.50),
        ("claude-sonnet-5-6", 2.0, 10.0, 2.50, 0.10),
        ("claude-sonnet-5-5", 2.0, 10.0, 2.50, 0.10),
        ("claude-sonnet-5", 2.0, 10.0, 2.50, 0.20),
        ("claude-sonnet-4-6", 3.0, 15.0, 3.75, 0.30),
        ("claude-haiku-5-5", 0.10, 0.50, 0.125, 0.01),
        ("claude-haiku-4-5", 1.0, 5.0, 1.25, 0.10),
    ];
    for (id, input, output, write, read) in table {
        let p = model_price(id);
        assert!(close(p.input, input), "{id} input {}", p.input);
        assert!(close(p.output, output), "{id} output {}", p.output);
        assert!(close(p.cache_write, write), "{id} write {}", p.cache_write);
        assert!(close(p.cache_read, read), "{id} read {}", p.cache_read);
        assert_eq!(price_per_million(id), (input, output), "{id}");
    }
}

#[test]
fn a_cached_read_is_counted_at_the_models_own_price() {
    // One million cache-read tokens and nothing else costs exactly the cache-read price.
    let opus = estimate_cost_usd_detailed("claude-opus-5-5", 0, 0, 1_000_000, 0);
    assert!(close(opus, 0.20), "opus 5.5 read {opus}");
    let fable = estimate_cost_usd_detailed("claude-fable-5-2", 0, 0, 1_000_000, 0);
    assert!(close(fable, 0.20), "fable 5.2 read (0.025x of $8) {fable}");
    let sonnet46 = estimate_cost_usd_detailed("claude-sonnet-4-6", 0, 0, 1_000_000, 0);
    assert!(
        close(sonnet46, 0.30),
        "sonnet 4.6 read (0.1x of $3) {sonnet46}"
    );
    let haiku_base = estimate_cost_usd_detailed("claude-haiku-5-5", 0, 0, 100_000, 0);
    assert!(
        close(haiku_base, 0.001),
        "haiku 5.5 base read (0.1x of $0.10/MTok) {haiku_base}"
    );
    let haiku_long = estimate_cost_usd_detailed("claude-haiku-5-5", 0, 0, 1_000_000, 0);
    assert!(
        close(haiku_long, 0.05),
        "haiku 5.5 long-prompt read (0.1x of $0.50/MTok) {haiku_long}"
    );
}

#[test]
fn a_mixed_turn_adds_each_kind_of_token_at_its_price() {
    // Opus 4.8: 1,000 in at $5, 2,000 written at $6.25, 100,000 read at $0.50, 100 out at $25
    // = 5,000 + 12,500 + 50,000 + 2,500 = 70,000 millionths of a dollar.
    let cost = estimate_cost_usd_detailed("claude-opus-4-8", 1_000, 2_000, 100_000, 100);
    assert!(close(cost, 0.07), "cost={cost}");
    assert!(close(
        estimate_cost_usd("claude-opus-5-5", 1_000_000, 0),
        4.0
    ));
}
