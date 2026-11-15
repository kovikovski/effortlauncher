package dev.effortlauncher.player;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/**
 * Визуализатор: спектр того, что звучит в системе (уровни присылает лаунчер).
 *
 * <p>Рисуется в настоящих пикселях экрана, а не в точках интерфейса игры: при масштабе
 * интерфейса 3 точка — это квадрат 3×3 пикселя, и полоски выходили «из кубиков». Уровни
 * приходят ~30 раз в секунду, а кадров больше — между сообщениями они плавно догоняют
 * новые значения ({@link PlayerConfig#VIS_SMOOTH}).
 */
public final class Visualizer {
    /** Показанные уровни 0–1, по порядку раскладки (см. {@link #targets}). */
    private static float[] shown = new float[0];
    private static long lastFrame;

    private Visualizer() {}

    /**
     * Рисует в прямоугольнике (точки интерфейса). {@code alpha} — общая прозрачность (0–1):
     * на экране настроек плеер бледнеет под мышью.
     */
    public static void draw(GuiGraphicsExtractor graphics, float x, float y, float width, float height, float alpha) {
        int guiScale = Math.max(1, Minecraft.getInstance().getWindow().getGuiScale());
        int w = Math.max(1, Math.round(width * guiScale));
        int h = Math.max(1, Math.round(height * guiScale));
        float[] levels = smooth(targets());

        int accent = PlayerConfig.accent();
        float opacity = PlayerConfig.VIS_OPACITY.get() / 100f * alpha;
        int top, bottom;
        switch (PlayerConfig.VIS_COLOR.get()) {
            case WHITE -> top = bottom = argb(0xE8E8E8, opacity);
            case GRADIENT -> {
                top = argb(accent, opacity * 0.35f);
                bottom = argb(accent, opacity);
            }
            default -> top = bottom = argb(accent, opacity);
        }

        graphics.pose().pushMatrix();
        graphics.pose().translate(x, y);
        graphics.pose().scale(1f / guiScale, 1f / guiScale);
        if (PlayerConfig.VIS_BACKGROUND.get()) {
            int background = (int) (PlayerConfig.OPACITY.get() * 2.55f * alpha) << 24 | 0x0A0A0A;
            graphics.fill(0, 0, w, h, background);
        }
        // Тонкая базовая линия — видно, где визуализатор, даже в тишине.
        graphics.fill(0, h - Math.max(1, guiScale / 2), w, h, argb(0x2A2A2A, alpha));
        switch (PlayerConfig.VIS_STYLE.get()) {
            case BARS -> bars(graphics, levels, w, h, top, bottom, guiScale);
            case WAVE -> wave(graphics, levels, w, h, top, bottom, false, guiScale);
            case LINE -> wave(graphics, levels, w, h, top, bottom, true, guiScale);
        }
        graphics.pose().popMatrix();
    }

    private static void bars(GuiGraphicsExtractor graphics, float[] levels, int w, int h, int top, int bottom, int guiScale) {
        int count = levels.length;
        if (count == 0) return;
        float step = w / (float) count;
        float gap = step * PlayerConfig.VIS_GAP.get() / 100f;
        for (int i = 0; i < count; i++) {
            int x0 = Math.round(i * step);
            int x1 = Math.max(x0 + 1, Math.round((i + 1) * step - gap));
            int barH = Math.round(levels[i] * h);
            if (barH <= 0) continue;
            graphics.fillGradient(x0, h - barH, x1, h, blend(top, bottom, levels[i]), bottom);
        }
    }

    /** Волна: между полосами — плавная кривая по каждому столбцу пикселей. */
    private static void wave(GuiGraphicsExtractor graphics, float[] levels, int w, int h, int top, int bottom, boolean line, int guiScale) {
        int count = levels.length;
        if (count < 2) return;
        int thickness = Math.max(1, guiScale * 2 / 3);
        int previous = -1;
        for (int px = 0; px < w; px++) {
            float t = px / (float) Math.max(1, w - 1) * (count - 1);
            int i = Math.min(count - 2, (int) t);
            float level = catmullRom(levels, i, t - i);
            int y = h - Math.round(Math.max(0, Math.min(1, level)) * h);
            if (line) {
                // Соединяем с соседним столбцом, чтобы на крутых местах линия не рвалась.
                int from = previous < 0 ? y : Math.min(previous, y);
                int to = previous < 0 ? y : Math.max(previous, y);
                graphics.fill(px, from, px + 1, Math.min(h, to + thickness), bottom);
                previous = y;
            } else if (y < h) {
                graphics.fillGradient(px, y, px + 1, h, top, bottom);
            }
        }
    }

    /** Кривая Катмулла — Рома через соседние точки: проходит через каждую полосу, без углов. */
    private static float catmullRom(float[] p, int i, float t) {
        float p0 = p[Math.max(0, i - 1)], p1 = p[i], p2 = p[i + 1], p3 = p[Math.min(p.length - 1, i + 2)];
        float t2 = t * t, t3 = t2 * t;
        return 0.5f * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
    }

    /** Уровни, которые сейчас прислал лаунчер, в порядке раскладки, 0–1. */
    private static float[] targets() {
        int[] raw = Bridge.bars();
        int n = PlayerConfig.VISUALIZER_BARS.get();
        boolean mirror = PlayerConfig.VIS_LAYOUT.get() == PlayerConfig.VisualizerLayout.MIRROR;
        float[] out = new float[mirror ? n * 2 : n];
        for (int i = 0; i < n; i++) {
            float left = level(raw, i), right = level(raw, n + i);
            if (mirror) {
                out[n - 1 - i] = left; // слева — от высоких к басам в центре
                out[n + i] = right;    // справа — от басов в центре к высоким
            } else {
                out[i] = (left + right) / 2;
            }
        }
        return out;
    }

    private static float level(int[] raw, int index) {
        return index < raw.length ? raw[index] / 100f : 0;
    }

    /** Показанные уровни догоняют новые — тем медленнее, чем выше «плавность». */
    private static float[] smooth(float[] target) {
        long now = System.nanoTime();
        float dt = lastFrame == 0 ? 0 : Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;
        if (shown.length != target.length) {
            shown = target.clone();
            return shown;
        }
        float smoothing = PlayerConfig.VIS_SMOOTH.get() / 100f;
        // Доля пути до цели за этот кадр — одинаково при любой частоте кадров.
        float step = smoothing <= 0 ? 1 : 1 - (float) Math.pow(smoothing, dt * 30);
        for (int i = 0; i < shown.length; i++) {
            shown[i] += (target[i] - shown[i]) * step;
        }
        return shown;
    }

    private static int argb(int rgb, float alpha) {
        return Math.round(Math.max(0, Math.min(1, alpha)) * 255) << 24 | (rgb & 0xFFFFFF);
    }

    /** Цвет между a (t=1) и b (t=0) — для верхушки столбика в градиенте. */
    private static int blend(int a, int b, float t) {
        int r = 0;
        for (int shift = 0; shift <= 24; shift += 8) {
            int ca = (a >>> shift) & 0xFF, cb = (b >>> shift) & 0xFF;
            r |= Math.round(cb + (ca - cb) * t) << shift;
        }
        return r;
    }
}
