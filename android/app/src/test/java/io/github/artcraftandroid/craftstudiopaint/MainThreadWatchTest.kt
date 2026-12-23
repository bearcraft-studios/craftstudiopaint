package io.github.artcraftandroid.craftstudiopaint

import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch

class MainThreadWatchTest {
    private fun stuckHere(at: CountDownLatch, go: CountDownLatch) {
        at.countDown()
        go.await()
    }

    @Test
    fun aStuckThreadsStackNamesWhereItIs() {
        val at = CountDownLatch(1)
        val go = CountDownLatch(1)
        val thread = Thread { stuckHere(at, go) }.apply { start() }
        at.await()
        val stack = MainThreadWatch.stackOf(thread)
        go.countDown()
        thread.join()
        assertTrue(stack, stack.startsWith("\n    at ") && stack.contains("stuckHere"))
        assertTrue(stack.lines().size <= MainThreadWatch.FRAMES + 1)
    }
}
