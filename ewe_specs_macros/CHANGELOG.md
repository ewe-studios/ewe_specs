# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs_macros-v0.4.2...ewe_specs_macros-v0.5.0) - 2026-12-21

### Added

- Support `#[smol_potat::test]` on asynchronous scenarios.
- Move the runtime attribute to the generated test. Check that each asynchronous scenario has one runtime marker.

## [0.4.2](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs_macros-v0.4.1...ewe_specs_macros-v0.4.2) - 2026-12-10

### Other

- Merge pull request #6 from ewe-studios/release-plz-2026-12-06T13-23-39Z
- Simplify async fixture preparation handling
- Add async specification fixtures

## [0.4.0](https://github.com/ewe-studios/ewe_specs/compare/ewe_specs_macros-v0.1.0...ewe_specs_macros-v0.4.0) - 2026-12-04

### Breaking

- rename `#[when]` to `#[scenario]`.
- allow a concrete plain specification.

### Documentation

- explain the protocol driver.

## [0.1.0](https://github.com/ewe-studios/ewe_specs/releases/tag/ewe_specs_macros-v0.1.0) - 2026-12-03

### Added

- support async scenarios
- add the ewe_specs specification test framework
