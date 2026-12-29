/** What a reply's `![…](…)` shows, by its path's ending: a picture, or
 * what plays; `null` is a file it only links to. */
export function kindOf(src: string) {
  const ext = src.split(".").at(-1)?.toLowerCase()
  if (
    ["png", "jpg", "jpeg", "gif", "webp", "avif", "bmp", "svg"].includes(
      ext ?? ""
    )
  )
    return "image"
  if (["mp4", "webm", "mov", "m4v", "ogv"].includes(ext ?? "")) return "video"
  if (["mp3", "wav", "ogg", "m4a", "aac", "flac"].includes(ext ?? ""))
    return "audio"
  return null
}
