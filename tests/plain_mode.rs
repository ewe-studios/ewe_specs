//! Plain-mode tests: one spec, two protocol drivers, one fresh case for each scenario.

use ewe_specs::{scenario, specification};

trait Counter {
    fn value(&self) -> i32;
    fn increment(&mut self);
    fn record(&mut self, event: &'static str);
    fn events(&self) -> Vec<&'static str>;
}

struct MemoryCounter {
    value: i32,
    events: Vec<&'static str>,
}

impl MemoryCounter {
    fn new() -> Self {
        Self {
            value: 0,
            events: vec!["new"],
        }
    }
}

impl Counter for MemoryCounter {
    fn value(&self) -> i32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }

    fn record(&mut self, event: &'static str) {
        self.events.push(event);
    }

    fn events(&self) -> Vec<&'static str> {
        self.events.clone()
    }
}

struct OtherCounter {
    value: i32,
    events: Vec<&'static str>,
}

impl OtherCounter {
    fn new() -> Self {
        Self {
            value: 0,
            events: vec!["new"],
        }
    }
}

impl Counter for OtherCounter {
    fn value(&self) -> i32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }

    fn record(&mut self, event: &'static str) {
        self.events.push(event);
    }

    fn events(&self) -> Vec<&'static str> {
        self.events.clone()
    }
}

struct CounterSpec<D> {
    protocol_driver: D,
}

#[specification(tests = counter_spec_tests)]
impl<D> CounterSpec<D>
where
    D: Counter,
{
    pub fn new(protocol_driver: D) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver.events(), vec!["new"]);
        self.protocol_driver.record("starts_at_zero");
        assert_eq!(self.protocol_driver.value(), 0);
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        self.protocol_driver.record("increments_by_one");
        self.protocol_driver.increment();
        assert_eq!(self.protocol_driver.value(), 1);
    }

    #[scenario]
    #[cfg(any())]
    pub fn a_scenario_that_never_compiles(&mut self) {
        panic!("this scenario is disabled");
    }
}

counter_spec_tests!(memory, MemoryCounter, MemoryCounter::new());
counter_spec_tests!(other, OtherCounter, OtherCounter::new());

struct ConcreteCounterSpec {
    protocol_driver: MemoryCounter,
}

#[specification(tests = concrete_counter_spec_tests)]
impl ConcreteCounterSpec {
    pub fn new(protocol_driver: MemoryCounter) -> Self {
        Self { protocol_driver }
    }

    #[scenario]
    pub fn starts_at_zero(&mut self) {
        assert_eq!(self.protocol_driver.value(), 0);
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        self.protocol_driver.increment();
        assert_eq!(self.protocol_driver.value(), 1);
    }
}

concrete_counter_spec_tests!(concrete_memory, MemoryCounter::new());

#[test]
fn run_calls_every_scenario_in_declaration_order() {
    let mut spec = CounterSpec::new(MemoryCounter::new());
    spec.run();

    assert_eq!(
        spec.protocol_driver.events(),
        vec!["new", "starts_at_zero", "increments_by_one"]
    );
}
