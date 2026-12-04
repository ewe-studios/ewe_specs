//! Scenario DSL tests: a spec over the production trait with a local DSL.

use ewe_specs::{scenario, specification};

trait Counter {
    fn value(&self) -> u32;
    fn increment(&mut self);
}

struct MemoryCounter {
    value: u32,
}

impl MemoryCounter {
    fn new() -> Self {
        Self { value: 0 }
    }
}

impl Counter for MemoryCounter {
    fn value(&self) -> u32 {
        self.value
    }

    fn increment(&mut self) {
        self.value += 1;
    }
}

struct CounterSpec<S> {
    service: S,
}

#[specification(tests = counter_spec_tests)]
impl<S> CounterSpec<S>
where
    S: Counter,
{
    pub fn new(service: S) -> Self {
        Self { service }
    }

    #[scenario]
    pub fn increments_by_one(&mut self) {
        let mut dsl = CounterDsl {
            service: &mut self.service,
            before: 0,
        };
        dsl.given_the_counter_starts_at_zero();
        dsl.when_i_increment_it_once();
        dsl.then_the_counter_reads_one();

        struct CounterDsl<'a, S> {
            service: &'a mut S,
            before: u32,
        }

        impl<'a, S: Counter> CounterDsl<'a, S> {
            fn given_the_counter_starts_at_zero(&mut self) {
                self.before = self.service.value();
                assert_eq!(self.before, 0);
            }

            fn when_i_increment_it_once(&mut self) {
                self.service.increment();
            }

            fn then_the_counter_reads_one(&mut self) {
                assert_eq!(self.service.value(), self.before + 1);
            }
        }
    }
}

counter_spec_tests!(acme, MemoryCounter, MemoryCounter::new());
