---
id: recorder-angle-names-control-chars
title: Multi-camera take file names keep control characters
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/multicam.rs]
depends: []
added: 2026-12-14
---
recorder::multicam::clean_segment (used by angle_filename for '<show> - take NN - <camera>.mp4') replaces only <>:"/\|?* and trims dots and spaces; a tab, newline or other control character inside a show's or a camera's name (a camera label from a USB device, a show name pasted from elsewhere) stays in the file name, which Windows refuses, so that angle's recording fails to open. recorder::files::clean_name already maps control characters to spaces and refuses device names (CON, NUL, COM1...); make clean_segment do the same, ideally by sharing clean_name's rules. Done: angle_filename never returns a control character or a reserved device name, with a unit test using 'cam\tA' and 'CON', and the property test an_angles_file_name_is_an_mp4_without_refused_characters in crates/lumap-sources/tests/parsers_prop.rs extended to assert no control characters.
