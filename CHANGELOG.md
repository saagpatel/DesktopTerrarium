# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added
- Plants, soil, jar and light drawn in code. A fern, moss and a succulent grow continuously from their own seeds.
- `--days N` looks ahead without touching the saved garden.

### Changed
- Full growth takes about 84 active hours. Active time carries over from older saves; the old file is kept as `state.v1.json`.

### Fixed
- Beetles and butterflies cross the garden at the same speed behind other windows as in front of them.
- Growth and the day cycle no longer slow to half speed behind other windows.
- The window title says when the garden is not being saved.
- Closing the window saves the garden, and it is also saved every minute instead of every five.

- Initial release
