# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs-v0.4.2...ewe_specs-v0.5.0) - 2026-12-21

### Added

- Run asynchronous scenarios with Smol through `#[smol_potat::test]`.
- Supply a seeded random source through `AliasGenerator::with_rng` for repeatable tests.
- Initialize static alias generators with a constant constructor. Clones share the sequence.
- Use `CachedAlias::with_generator` to keep one identity per role.

### Changed

- Replace the global counter with generator-local state and 128 random bits per allocation.
- **Breaking change.** Replace direct `Alias::new` calls with `CachedAlias::identity` in all configurations.
- **Breaking change.** Construct each cache with `CachedAlias::with_generator`. Remove `CachedAlias::new` and `CachedAlias::default`.
- Supply a random source by default. Enable `get_random_rng` to use `AliasGenerator::new`.

## [0.4.2](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs-v0.4.1...ewe_specs-v0.4.2) - 2026-12-10

### Other

- Add async specification fixtures

## [0.4.1](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs-v0.4.0...ewe_specs-v0.4.1) - 2026-12-06

### Added

- add CachedAlias for stable test values
- add the Alias test value type

### Added

- add `Alias`, a concrete type for test values that are unique in the run.
- add `CachedAlias`, a cache that returns the same alias for the same role name.

## [0.4.0](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs-v0.1.0...ewe_specs-v0.4.0) - 2026-12-04

### Breaking

- rename the test driver to protocol driver. `Fixture::Driver` is now `Fixture::ProtocolDriver`, and `Fixture::driver()` is now `Fixture::protocol_driver()`.
- rename `#[when]` to `#[scenario]`.

### Added

- allow a concrete plain specification. The test macro takes `(module, make)`.
- show a scenario DSL with a local DSL.

### Documentation

- explain protocol drivers and the business interface.
- state where the production code and the test code live.

## [0.1.0](https://github.com/ewe-studios/ewe_specs/releases/tag/ewe_specs-v0.1.0) - 2026-12-03

### Added

- support async scenarios
- add the ewe_specs specification test framework
