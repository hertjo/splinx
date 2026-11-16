/** Sample lines of the neural voices, each with a plain audio player (`public/media/voices/<voice>.m4a`). */
export function VoiceSamples({ voices }: { voices: { id: string; label: string }[] }) {
  return (
    <div className="sx-voices not-prose">
      {voices.map((v) => (
        <div key={v.id} className="sx-voice">
          <div className="sx-voice-name">
            <code>{v.id}</code>
            <span>{v.label}</span>
          </div>
          <audio controls preload="none" src={`/media/voices/${v.id}.m4a`} />
        </div>
      ))}
    </div>
  );
}
