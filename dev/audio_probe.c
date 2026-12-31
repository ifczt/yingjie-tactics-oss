// Check whether the default output can start quad-snd's 44.1 kHz stereo format.
// Only zero samples are submitted. No recording, device or mixer changes.
#include <AudioToolbox/AudioToolbox.h>
#include <string.h>
static void done(void *ctx, AudioQueueRef q, AudioQueueBufferRef b) {}
int main(void) {
    const AudioStreamBasicDescription pcm = {
        .mSampleRate = 44100, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        .mBytesPerPacket = 8, .mFramesPerPacket = 1, .mBytesPerFrame = 8,
        .mChannelsPerFrame = 2, .mBitsPerChannel = 32
    };
    AudioQueueRef output;
    if (AudioQueueNewOutput(&pcm, done, NULL, NULL, NULL, 0, &output)) return 1;
    int result = 1;
    for (int i = 0; i < 2; ++i) {
        AudioQueueBufferRef buf;
        if (AudioQueueAllocateBuffer(output, 4096*8, &buf)) goto finish;
        buf->mAudioDataByteSize = 4096*8;
        memset(buf->mAudioData, 0, buf->mAudioDataByteSize);
        if (AudioQueueEnqueueBuffer(output, buf, 0, NULL)) goto finish;
    }
    result = AudioQueueStart(output, NULL) != 0;
finish:
    AudioQueueDispose(output, true);
    return result;
}
