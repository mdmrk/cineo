package io.github.mdmrk.cineo

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

internal class Startup<T>(scope: CoroutineScope, worker: CoroutineDispatcher, loading: T, open: () -> T) {
    private val states = MutableStateFlow(loading)
    val state: StateFlow<T> = states

    init {
        scope.launch(worker) { states.value = open() }
    }
}
