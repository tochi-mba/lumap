using System;

namespace LumapKinectBridge
{
    /// <summary>
    /// Adaptive depth background model, 3x3 speckle-filtered foreground mask builder,
    /// and closest foreground hand-blob detector for skeleton-free tracking fallback.
    /// </summary>
    public sealed class DepthForeground
    {
        private const int MinDepthMm = 400;
        private const int MaxDepthMm = 8000;
        private const float DeltaThresholdMm = 140.0f;
        private const int SeedFrames = 15;
        private const float BgEmaAlpha = 0.01f;
        private const int MinSpeckleNeighbors = 4;
        private const int BlobDepthBandMm = 160;
        private const int MinBlobPixels = 60;
        private const float PinchWallBandM = 0.14f;

        private float[] _bgDepthMm;
        private byte[] _bgSamples;
        private byte[] _rawDelta;
        private int[] _visitStamp;
        private int[] _queue;
        private int[] _depthHist;
        private int _currentStamp;
        private int _capacity;

        public int LastForegroundCount { get; private set; }

        private void EnsureBuffers(int pixelCount)
        {
            if (_capacity == pixelCount && _bgDepthMm != null)
            {
                return;
            }
            _capacity = pixelCount;
            _bgDepthMm = new float[pixelCount];
            _bgSamples = new byte[pixelCount];
            _rawDelta = new byte[pixelCount];
            _visitStamp = new int[pixelCount];
            _queue = new int[pixelCount];
            if (_depthHist == null)
            {
                _depthHist = new int[MaxDepthMm + 1];
            }
            _currentStamp = 0;
            LastForegroundCount = 0;
        }

        public void BuildForegroundMask(
            ushort[] depthMm,
            byte[] playerMask,
            byte[] outSilhouette,
            int width,
            int height,
            float wallPlaneZM)
        {
            if (depthMm == null || outSilhouette == null || width <= 0 || height <= 0
                || width > (int)WireProtocol.MaxFrameWidth || height > (int)WireProtocol.MaxFrameHeight)
            {
                LastForegroundCount = 0;
                return;
            }
            int px = checked(width * height);
            if (depthMm.Length < px || outSilhouette.Length < px)
            {
                LastForegroundCount = 0;
                return;
            }

            EnsureBuffers(px);
            float wallMm = (BridgeHelpers.IsFinite(wallPlaneZM) && wallPlaneZM > 0.1f)
                ? wallPlaneZM * 1000.0f
                : 2200.0f;

            // Pass 1: flag raw depth-delta candidates against adaptive background or wall fallback.
            for (int i = 0; i < px; i++)
            {
                int d = depthMm[i];
                bool valid = d >= MinDepthMm && d < MaxDepthMm;
                float bgOrWallMm = (_bgSamples[i] >= SeedFrames && _bgDepthMm[i] >= MinDepthMm)
                    ? _bgDepthMm[i]
                    : wallMm;
                _rawDelta[i] = (valid && d < (bgOrWallMm - DeltaThresholdMm)) ? (byte)1 : (byte)0;
            }

            // Pass 2: apply 3x3 speckle filter on depth-delta pixels, union with player mask,
            // and seed/update the adaptive background model only on non-foreground pixels.
            int fgCount = 0;
            for (int y = 0; y < height; y++)
            {
                int row = y * width;
                int y0 = y > 0 ? y - 1 : 0;
                int y1 = y < height - 1 ? y + 1 : height - 1;
                for (int x = 0; x < width; x++)
                {
                    int i = row + x;
                    bool hasPlayer = playerMask != null && i < playerMask.Length && playerMask[i] > 0;
                    bool fg = hasPlayer;

                    if (!fg && _rawDelta[i] != 0)
                    {
                        int x0 = x > 0 ? x - 1 : 0;
                        int x1 = x < width - 1 ? x + 1 : width - 1;
                        int neighbors = 0;
                        for (int ny = y0; ny <= y1; ny++)
                        {
                            int nRow = ny * width;
                            for (int nx = x0; nx <= x1; nx++)
                            {
                                int ni = nRow + nx;
                                if (ni != i && _rawDelta[ni] != 0)
                                {
                                    neighbors++;
                                }
                            }
                        }
                        if (neighbors >= MinSpeckleNeighbors)
                        {
                            fg = true;
                        }
                    }

                    outSilhouette[i] = fg ? (byte)255 : (byte)0;
                    if (fg)
                    {
                        fgCount++;
                    }

                    int d = depthMm[i];
                    if (d >= MinDepthMm && d < MaxDepthMm)
                    {
                        byte samples = _bgSamples[i];
                        if (samples < SeedFrames)
                        {
                            if (!hasPlayer)
                            {
                                samples++;
                                _bgSamples[i] = samples;
                                _bgDepthMm[i] += (d - _bgDepthMm[i]) / samples;
                            }
                        }
                        else if (!fg)
                        {
                            _bgDepthMm[i] = _bgDepthMm[i] * (1.0f - BgEmaAlpha) + d * BgEmaAlpha;
                        }
                    }
                }
            }

            LastForegroundCount = fgCount;
        }

        public bool FindClosestHandBlob(
            ushort[] depthMm,
            byte[] silhouette,
            int width,
            int height,
            float wallPlaneZM,
            out float u,
            out float v,
            out float zM,
            out bool pinch)
        {
            u = 0.0f;
            v = 0.0f;
            zM = 0.0f;
            pinch = false;

            if (depthMm == null || silhouette == null || width <= 0 || height <= 0
                || width > (int)WireProtocol.MaxFrameWidth || height > (int)WireProtocol.MaxFrameHeight)
            {
                return false;
            }
            int px = checked(width * height);
            if (depthMm.Length < px || silhouette.Length < px)
            {
                return false;
            }

            EnsureBuffers(px);

            int minDepth = int.MaxValue;
            for (int i = 0; i < px; i++)
            {
                if (silhouette[i] == 0)
                {
                    continue;
                }
                int d = depthMm[i];
                if (d >= MinDepthMm && d < MaxDepthMm && d < minDepth)
                {
                    minDepth = d;
                }
            }

            if (minDepth == int.MaxValue)
            {
                return false;
            }

            int bandMax = minDepth + BlobDepthBandMm;
            if (bandMax > MaxDepthMm)
            {
                bandMax = MaxDepthMm;
            }

            _currentStamp++;
            if (_currentStamp == int.MaxValue)
            {
                Array.Clear(_visitStamp, 0, px);
                _currentStamp = 1;
            }
            int stamp = _currentStamp;

            int bestCount = 0;
            double bestSumX = 0.0;
            double bestSumY = 0.0;
            int bestSeed = -1;

            for (int i = 0; i < px; i++)
            {
                if (_visitStamp[i] == stamp || silhouette[i] == 0)
                {
                    continue;
                }
                int d0 = depthMm[i];
                if (d0 < minDepth || d0 > bandMax)
                {
                    continue;
                }

                int head = 0;
                int tail = 0;
                _queue[tail++] = i;
                _visitStamp[i] = stamp;

                int count = 0;
                double sumX = 0.0;
                double sumY = 0.0;

                while (head < tail)
                {
                    int cur = _queue[head++];
                    int cy = cur / width;
                    int cx = cur - cy * width;
                    count++;
                    sumX += cx;
                    sumY += cy;

                    if (cx > 0)
                    {
                        int ni = cur - 1;
                        if (_visitStamp[ni] != stamp && silhouette[ni] != 0)
                        {
                            int nd = depthMm[ni];
                            if (nd >= minDepth && nd <= bandMax)
                            {
                                _visitStamp[ni] = stamp;
                                _queue[tail++] = ni;
                            }
                        }
                    }
                    if (cx + 1 < width)
                    {
                        int ni = cur + 1;
                        if (_visitStamp[ni] != stamp && silhouette[ni] != 0)
                        {
                            int nd = depthMm[ni];
                            if (nd >= minDepth && nd <= bandMax)
                            {
                                _visitStamp[ni] = stamp;
                                _queue[tail++] = ni;
                            }
                        }
                    }
                    if (cy > 0)
                    {
                        int ni = cur - width;
                        if (_visitStamp[ni] != stamp && silhouette[ni] != 0)
                        {
                            int nd = depthMm[ni];
                            if (nd >= minDepth && nd <= bandMax)
                            {
                                _visitStamp[ni] = stamp;
                                _queue[tail++] = ni;
                            }
                        }
                    }
                    if (cy + 1 < height)
                    {
                        int ni = cur + width;
                        if (_visitStamp[ni] != stamp && silhouette[ni] != 0)
                        {
                            int nd = depthMm[ni];
                            if (nd >= minDepth && nd <= bandMax)
                            {
                                _visitStamp[ni] = stamp;
                                _queue[tail++] = ni;
                            }
                        }
                    }
                }

                if (count > bestCount)
                {
                    bestCount = count;
                    bestSumX = sumX;
                    bestSumY = sumY;
                    bestSeed = i;
                }
            }

            if (bestCount < MinBlobPixels || bestSeed < 0)
            {
                return false;
            }

            // Re-walk the winning component to compute exact median depth without allocating.
            Array.Clear(_depthHist, minDepth, bandMax - minDepth + 1);
            int mStamp = ++_currentStamp;
            if (_currentStamp == int.MaxValue)
            {
                Array.Clear(_visitStamp, 0, px);
                _currentStamp = 1;
                mStamp = 1;
            }
            int qHead = 0;
            int qTail = 0;
            _queue[qTail++] = bestSeed;
            _visitStamp[bestSeed] = mStamp;
            while (qHead < qTail)
            {
                int cur = _queue[qHead++];
                int cy = cur / width;
                int cx = cur - cy * width;
                _depthHist[depthMm[cur]]++;

                if (cx > 0)
                {
                    int ni = cur - 1;
                    if (_visitStamp[ni] != mStamp && silhouette[ni] != 0)
                    {
                        int nd = depthMm[ni];
                        if (nd >= minDepth && nd <= bandMax)
                        {
                            _visitStamp[ni] = mStamp;
                            _queue[qTail++] = ni;
                        }
                    }
                }
                if (cx + 1 < width)
                {
                    int ni = cur + 1;
                    if (_visitStamp[ni] != mStamp && silhouette[ni] != 0)
                    {
                        int nd = depthMm[ni];
                        if (nd >= minDepth && nd <= bandMax)
                        {
                            _visitStamp[ni] = mStamp;
                            _queue[qTail++] = ni;
                        }
                    }
                }
                if (cy > 0)
                {
                    int ni = cur - width;
                    if (_visitStamp[ni] != mStamp && silhouette[ni] != 0)
                    {
                        int nd = depthMm[ni];
                        if (nd >= minDepth && nd <= bandMax)
                        {
                            _visitStamp[ni] = mStamp;
                            _queue[qTail++] = ni;
                        }
                    }
                }
                if (cy + 1 < height)
                {
                    int ni = cur + width;
                    if (_visitStamp[ni] != mStamp && silhouette[ni] != 0)
                    {
                        int nd = depthMm[ni];
                        if (nd >= minDepth && nd <= bandMax)
                        {
                            _visitStamp[ni] = mStamp;
                            _queue[qTail++] = ni;
                        }
                    }
                }
            }

            int target = (bestCount - 1) / 2;
            int acc = 0;
            int medianMm = minDepth;
            for (int d = minDepth; d <= bandMax; d++)
            {
                acc += _depthHist[d];
                if (acc > target)
                {
                    medianMm = d;
                    break;
                }
            }

            u = BridgeHelpers.Clamp01((float)(bestSumX / bestCount) / width);
            v = BridgeHelpers.Clamp01((float)(bestSumY / bestCount) / height);
            zM = medianMm * 0.001f;
            pinch = Math.Abs(zM - wallPlaneZM) <= PinchWallBandM;
            return true;
        }
    }
}
