# iReal Pro fixtures

Our own fixture tunes (`../*.chart`), written the way iReal Pro stores them:

- `fixtures.html`: a playlist page like iReal Pro's HTML export. It holds one
  `irealb://` link with five songs and the playlist name "Guidetone Fixtures"; each
  chart is obfuscated and the link percent-encoded.
- `tuesday-blues.txt`: one song as an older `irealbook://` link (plain chart).

These were written by hand from the format as documented (iReal Pro's custom chord
chart protocol and open-source readers), then encoded by a script. They are not
exported from the app itself, so the importer is checked against our reading of the
format. A real exported playlist is the test that settles it (Phase 8, step 2).
