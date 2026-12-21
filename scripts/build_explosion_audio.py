"""Generate the original synthetic game explosion effect."""
from pathlib import Path
import wave, struct, random, math
rng=random.Random(27)
rate=22050
samples=[]
for i in range(int(rate*0.65)):
    t=i/rate
    sample=(rng.uniform(-1,1)*0.35+math.sin(2*math.pi*(80*t-35*t*t))*0.35)*math.exp(-t*8)
    samples.append(struct.pack("<h",int(max(-1,min(1,sample))*32767)))
output=Path(__file__).resolve().parents[1]/"assets/audio/explosion.wav"
with wave.open(str(output),"wb") as stream:
    stream.setnchannels(1)
    stream.setsampwidth(2)
    stream.setframerate(rate)
    stream.writeframes(b"".join(samples))
