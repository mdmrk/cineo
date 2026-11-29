package io.github.mdmrk.cineo

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SubtitleFontTest {
    private fun folder(): File = Files.createTempDirectory("fonts").toFile().resolve("nested")

    @Test
    fun theFontIsTheOnlyFileInTheFolderAndAnOlderCopyIsReplaced() {
        val dir = folder()
        installSubtitleFont("a longer old font".byteInputStream(), dir)
        installSubtitleFont("font".byteInputStream(), dir)
        val files = dir.listFiles().orEmpty()
        assertEquals(1, files.size)
        assertArrayEquals("font".toByteArray(), files[0].readBytes())
    }

    @Test
    fun aFontWrittenAfterTheApkIsKept() {
        val dir = folder()
        installSubtitleFont("font".byteInputStream(), dir)
        val written = dir.listFiles().orEmpty().single().lastModified()
        assertTrue(subtitleFontCurrent(dir, apkModifiedMs = written))
        assertTrue(subtitleFontCurrent(dir, apkModifiedMs = written - 1000))
    }

    @Test
    fun anApkNewerThanTheFontInstallsItAgain() {
        val dir = folder()
        installSubtitleFont("font".byteInputStream(), dir)
        val written = dir.listFiles().orEmpty().single().lastModified()
        assertFalse(subtitleFontCurrent(dir, apkModifiedMs = written + 1000))
    }

    @Test
    fun aMissingOrEmptyFontIsInstalled() {
        val dir = folder()
        assertFalse(subtitleFontCurrent(dir, apkModifiedMs = 0))
        installSubtitleFont("".byteInputStream(), dir)
        assertFalse(subtitleFontCurrent(dir, apkModifiedMs = 0))
    }
}
