package io.github.mdmrk.cineo

class AwakeLease(private val leaseMs: Long, private val clock: () -> Long) {
    private var since: Long? = null

    fun due(held: Boolean): Boolean {
        val now = clock()
        val start = since
        val due = !held || start == null || now - start >= leaseMs / 2
        if (due) since = now
        return due
    }

    fun ended() {
        since = null
    }
}
