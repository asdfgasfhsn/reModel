// youtube.txt: the title and description (with the CHANGELOG link) the owner pastes
// into YouTube by hand. Pure; tested. No chapters: YouTube needs at least three, each
// 10 s or longer, and a video this short reads better without them.
export const LINK_LABEL = 'Everything in this release:';   // the template in docs/release-video.md
export const SUBTITLE_LABEL = 'Subtitles: upload';

// subtitles: the .srt file's name, when the video is narrated (the same lines, the same times).
export function youtubeText(data, { subtitles } = {}) {
  const v = data.version;
  const title = `reModel ${v}: ${data.title.text}`;
  const repo = data.repo.text.replace(/^https?:\/\//, '');
  const link = `https://${repo}/blob/v${v}/CHANGELOG.md`;
  const said = [data.hook.say?.text, ...(data.beats || []).map(b => b.say?.text), data.end.say?.text].filter(Boolean);
  const lines = said.length ? said : [data.hook.lead?.text, ...(data.end.lines || []).map(l => l.text)].filter(Boolean);
  const text = `TITLE\n${title}\n\nDESCRIPTION\n${lines.join('\n')}\n\n${LINK_LABEL} ${link}\n` + (subtitles ? `\n${SUBTITLE_LABEL} ${subtitles} as the video's English captions.\n` : '');
  return { title, link, text, notes: [] };
}
