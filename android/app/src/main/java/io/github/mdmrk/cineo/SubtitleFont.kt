package io.github.mdmrk.cineo

import java.io.File
import java.io.InputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

private const val FONT = "Inter-Regular.ttf"

fun subtitleFontCurrent(dir: File, apkModifiedMs: Long): Boolean {
    val font = dir.resolve(FONT)
    return font.isFile && font.length() > 0 && font.lastModified() >= apkModifiedMs
}

fun installSubtitleFont(font: InputStream, dir: File) {
    dir.mkdirs()
    val partial = dir.resolve("$FONT.partial")
    partial.outputStream().use { font.copyTo(it) }
    Files.move(
        partial.toPath(),
        dir.resolve(FONT).toPath(),
        StandardCopyOption.REPLACE_EXISTING,
        StandardCopyOption.ATOMIC_MOVE,
    )
}
