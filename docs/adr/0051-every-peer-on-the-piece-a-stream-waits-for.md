# 0051. Every peer on the piece a stream waits for

- Status: Accepted
- Date: 2026-12-10

## Context
ADR-0015 lets the next 4 pieces a stream needs take up to 2 helper peers
besides their owner. A real start (VERIFIED 2026-12-10, `cineo -v` with the
range logs of `cineo-stream`, a season pack with 16 MiB pieces, resuming at
26 % of a 762 MB episode) still took 2 min 45 s to the first frame:

- 56 s for the first piece of the file, 46 s for the last one (mpv reads
  the Matroska Cues there), about 63 s for the piece after the resume
  point (INFERRED: rqbit's piece logs were off in that run). Each wait is
  one 16 MiB piece.
- While mpv waited, other peers reported `no pieces to request` or kept
  downloading later pieces, which then completed together: mpv started
  with over 120 s buffered.

From the fork's source (VERIFIED, `piece_tracker.rs`,
`torrent_state/live/mod.rs` at `984d0a4f`): a peer asks for every chunk of
the piece it reserved before it picks another piece, so a peer busy with a
later piece never helps; at most 2 helpers join an urgent piece; both
helpers ask for the chunks from the end, so the second repeats the first.

## Options considered
1. Raise `URGENT_PIECES` and `MAX_HELPERS`. More duplicate chunks; busy
   peers still do not help.
2. **Treat the piece a stream is blocked on apart: any peer that has it
   joins, peers on one piece ask for different chunks, and a peer leaves
   its own piece for a while to help.**
3. Ask for the first and last pieces and the resume point when a torrent
   opens. Overlaps the waits but does not shorten them alone; added on top
   of option 2 (below).

## Decision
Option 2, in the fork (commit `61df00c5` on `main`):

- A piece is blocked when a stream's read waits for it (the stream has
  registered a waker). A stream that starts waiting wakes the peers'
  requesters.
- Picking a piece, a peer first takes a blocked piece it has: as owner if
  no one downloads it, else as a helper while some missing chunk is asked
  from no one. There is no helper limit for blocked pieces; other urgent
  pieces keep ADR-0015's rule.
- Before each chunk, a peer on a piece that is not blocked checks for a
  blocked piece it could help with. If there is one it parks its own
  piece, which stays in flight under it, helps until it has nothing left
  to ask for there, and goes back.
- Every peer on a piece asks for the first missing chunk no one asked for.
  Once each missing chunk is asked for, a peer may ask for one it has not
  asked for itself (endgame). A dead peer's or robbed owner's requests no
  longer count.
- With a lookahead of zero (Cineo's refill holds 120 s) no piece counts
  as blocked, so the download stays paused (fork commit `2be08f8b`).

Option 3, in Cineo, on top:

- When a torrent opens, `cineo-stream` opens background streams of its
  own (`stream_in_background`, fork commit `fb5c11db`), first at the
  file's last byte and then, when playback resumes, at the resume point,
  and reads one byte from each. Their reads wait like the player's, so
  their pieces get the swarm while the start of the file comes. Pieces the
  player waits for go first; background streams follow in the order they
  were opened, since mpv reads the end of a Matroska file before it seeks.
  The resume point is estimated from the saved position and duration as a
  share of the file size (`prefetch_offsets`); `Resume` in
  `TorrentRequest` carries them. The streams stay open until the torrent
  stops, so their pieces stay in the window.

## Consequences
- The wait for one piece is bounded by the swarm's total speed instead of
  three peers' (INFERRED; to be measured with the same episode and the
  range logs).
- More duplicate chunks at the end of a blocked piece, and more peers that
  may send a chunk that is dropped because the piece completed
  (TECHNICAL_DEBT.md, "shared urgent pieces").
- A parked piece can still be stolen by the slow-peer rule; its downloaded
  chunks stay.
- A file that mpv does not read at its end (an MP4 with `moov` first)
  costs one piece downloaded for nothing. A resume estimate in the wrong
  piece costs one, and the wait for the right one is not overlapped
  (INFERRED: in three starts of the measured file mpv's seek fell in the
  estimated piece or the next).
- Core tests: `a_resume_point_needs_a_position_inside_a_known_duration`,
  `the_end_and_then_the_estimated_resume_point_are_fetched_ahead`,
  `a_torrent_resumed_where_it_was_left_names_its_resume_point`.
- The fork's tests: `peers_on_one_piece_ask_for_different_chunks_until_none_is_left`,
  `a_blocked_piece_takes_helpers_past_the_urgent_limit_while_chunks_are_free`,
  `a_peer_helps_only_with_blocked_pieces_it_has_and_does_not_download`,
  `a_dead_or_robbed_peer_gives_its_chunks_back`,
  `blocked_pieces_come_in_stream_order_with_background_streams_last`.

## Rejected alternatives
- Option 1: does not reach the peers busy with other pieces, which were
  most of them in the measured start.
- Option 3 alone: the three waits would overlap but each would stay about a
  minute with these pieces.
- Measured with option 2 only (VERIFIED 2026-12-10, same episode and
  resume point): 38.8 s, 11.7 s and 13.9 s, 64.5 s to the first frame
  instead of 165 s; the three waits still followed one another.
- Measured with option 3 too, before background streams went last and
  with two resume pieces (VERIFIED 2026-12-10): the start in 5.9 s, the
  resume piece ready before mpv asked, the last piece after 32 s because
  blocked pieces went by piece number; 32 s to the first frame.
