package dev.effortlauncher.player;

import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.jspecify.annotations.Nullable;

/**
 * Плеер на экране игры — в духе лаунчера: тёмная панель, тонкая рамка, акцентная полоска
 * слева. Два независимых элемента: панель (обложка, название, время, прогресс — или одна
 * строка) и визуализатор ({@link Visualizer}) — под панелью или в своём месте. Где они и
 * какого размера — {@link #panelBox} и {@link #visualizerBox}, ими же пользуется экран
 * «Расположить» ({@link LayoutScreen}).
 */
public final class Hud {
    private static final Identifier COVER = Identifier.fromNamespaceAndPath(EffortPlayer.MODID, "cover");

    /** Отступ от краёв экрана, когда элемент прижат к краю. */
    public static final int MARGIN = 4;
    private static final int PAD = 5;
    private static final int COVER_SIZE = 34;
    private static final int COMPACT_HEIGHT = 15;
    /** Промежуток между панелью и прилепленным визуализатором. */
    private static final int GAP = 2;

    private static final int TEXT = 0xE8E8E8;
    private static final int TEXT_DIM = 0x8C8C8C;
    private static final int BORDER = 0x262626;
    private static final int TRACK = 0x2A2A2A;

    private static @Nullable String coverKey;
    private static @Nullable DynamicTexture coverTexture;

    /** Прямоугольник на экране, точки интерфейса. */
    public record Box(float x, float y, float width, float height) {
        public boolean contains(double px, double py) {
            return px >= x && px < x + width && py >= y && py < y + height;
        }
    }

    private Hud() {}

    /** Слой HUD: рисуется поверх игры каждый кадр. Спрятанный по F1 интерфейс игра не рисует. */
    public static void extract(GuiGraphicsExtractor graphics, DeltaTracker delta) {
        Minecraft minecraft = Minecraft.getInstance();
        if (!PlayerConfig.ENABLED.get()
            || (PlayerConfig.HIDE_IN_SCREENS.get() && minecraft.gui.screen() != null)
            || !visible()) {
            Bridge.wantBars(0);
            return;
        }
        draw(graphics, 1f);
    }

    /** Виден ли плеер сейчас по настройке «когда прятать». */
    public static boolean visible() {
        Bridge.NowPlaying now = Bridge.nowPlaying();
        return switch (PlayerConfig.AUTO_HIDE.get()) {
            case NEVER -> true;
            case NOTHING_PLAYING -> now != null;
            case PAUSED -> now != null && now.playing();
        };
    }

    /** Рисует панель и визуализатор на своих местах; {@code alpha} — общая прозрачность. */
    public static void draw(GuiGraphicsExtractor graphics, float alpha) {
        Bridge.NowPlaying now = Bridge.nowPlaying();
        boolean visualizer = PlayerConfig.SHOW_VISUALIZER.get();
        Bridge.wantBars(visualizer && now != null && now.playing() ? PlayerConfig.VISUALIZER_BARS.get() : 0);

        int screenW = graphics.guiWidth(), screenH = graphics.guiHeight();
        drawPanel(graphics, panelBox(screenW, screenH), now, alpha);
        if (visualizer) {
            Box box = visualizerBox(screenW, screenH);
            Visualizer.draw(graphics, box.x(), box.y(), box.width(), box.height(), alpha);
        }
    }

    /**
     * Превью для экрана настроек: панель, под ней визуализатор (свой размер, если он отдельно)
     * — ужатые так, чтобы влезть в прямоугольник; по центру его.
     */
    public static void drawPreview(GuiGraphicsExtractor graphics, float x, float y, float maxW, float maxH) {
        Bridge.NowPlaying now = Bridge.nowPlaying();
        boolean visualizer = PlayerConfig.SHOW_VISUALIZER.get();
        Bridge.wantBars(visualizer && now != null && now.playing() ? PlayerConfig.VISUALIZER_BARS.get() : 0);

        int screenW = graphics.guiWidth(), screenH = graphics.guiHeight();
        Box panel = panelBox(screenW, screenH);
        Box vis = visualizer ? visualizerBox(screenW, screenH) : new Box(0, 0, 0, 0);
        float gap = visualizer ? 6 : 0;
        float totalW = Math.max(panel.width(), vis.width());
        float totalH = panel.height() + gap + vis.height();
        float fit = Math.min(1f, Math.min(maxW / totalW, maxH / totalH));

        graphics.pose().pushMatrix();
        graphics.pose().translate(x + (maxW - totalW * fit) / 2, y + (maxH - totalH * fit) / 2);
        graphics.pose().scale(fit, fit);
        drawPanel(graphics, new Box((totalW - panel.width()) / 2, 0, panel.width(), panel.height()), now, 1f);
        if (visualizer) {
            Visualizer.draw(graphics, (totalW - vis.width()) / 2, panel.height() + gap, vis.width(), vis.height(), 1f);
        }
        graphics.pose().popMatrix();
    }

    // --- Где что ---

    /** Панель: размер из настроек (с масштабом), место — доли свободного места экрана. */
    public static Box panelBox(int screenW, int screenH) {
        float scale = PlayerConfig.SCALE.get() / 100f;
        Font font = Minecraft.getInstance().font;
        float w = (PlayerConfig.STYLE.get() == PlayerConfig.Style.FULL
            ? PlayerConfig.PANEL_WIDTH.get()
            : compactWidth(font, Bridge.nowPlaying())) * scale;
        float h = panelHeight() * scale;
        return new Box(place(PlayerConfig.PANEL_X.get(), screenW, w), place(PlayerConfig.PANEL_Y.get(), screenH, h), w, h);
    }

    /**
     * Визуализатор: прилеплен — под панелью её ширины (а если панель у нижнего края — над ней),
     * отдельно — своё место и ширина.
     */
    public static Box visualizerBox(int screenW, int screenH) {
        float scale = PlayerConfig.SCALE.get() / 100f;
        if (PlayerConfig.VIS_ATTACHED.get()) {
            Box panel = panelBox(screenW, screenH);
            float h = PlayerConfig.VIS_HEIGHT.get() * scale;
            float below = panel.y() + panel.height() + GAP * scale;
            float y = below + h <= screenH - MARGIN ? below : panel.y() - GAP * scale - h;
            return new Box(panel.x(), y, panel.width(), h);
        }
        float w = PlayerConfig.VIS_WIDTH.get();
        float h = PlayerConfig.VIS_HEIGHT.get();
        return new Box(place(PlayerConfig.VIS_X.get(), screenW, w), place(PlayerConfig.VIS_Y.get(), screenH, h), w, h);
    }

    /** Доля 0–1000 свободного места → координата (с отступом от краёв). */
    private static float place(int fraction, int screen, float size) {
        float free = Math.max(0, screen - size - MARGIN * 2);
        return MARGIN + free * fraction / 1000f;
    }

    /** Обратно: координата левого (верхнего) края → доля 0–1000. */
    public static int fraction(float position, int screen, float size) {
        float free = screen - size - MARGIN * 2;
        if (free <= 0) return 0;
        return Math.round(Math.max(0, Math.min(1, (position - MARGIN) / free)) * 1000);
    }

    private static int panelHeight() {
        if (PlayerConfig.STYLE.get() == PlayerConfig.Style.COMPACT) return COMPACT_HEIGHT;
        if (PlayerConfig.SHOW_COVER.get()) return COVER_SIZE + PAD * 2;
        return PlayerConfig.SHOW_PROGRESS.get() ? 42 : 30;
    }

    // --- Панель ---

    private static void drawPanel(GuiGraphicsExtractor graphics, Box box, Bridge.@Nullable NowPlaying now, float alpha) {
        Font font = Minecraft.getInstance().font;
        float scale = PlayerConfig.SCALE.get() / 100f;
        int width = Math.round(box.width() / scale);
        int height = panelHeight();
        int accent = color(PlayerConfig.accent(), alpha);

        graphics.pose().pushMatrix();
        graphics.pose().translate(box.x(), box.y());
        graphics.pose().scale(scale, scale);
        graphics.fill(0, 0, width, height, color(0x0A0A0A, alpha * PlayerConfig.OPACITY.get() / 100f));
        if (PlayerConfig.BORDER.get()) {
            graphics.outline(0, 0, width, height, color(BORDER, alpha));
        }
        if (PlayerConfig.STRIPE.get()) {
            graphics.fill(0, 0, 2, height, now != null && now.playing() ? accent : color(BORDER, alpha));
        }
        if (PlayerConfig.STYLE.get() == PlayerConfig.Style.FULL) {
            drawFull(graphics, font, now, width, accent, alpha);
        } else {
            drawCompact(graphics, font, now, width, accent, alpha);
        }
        graphics.pose().popMatrix();
    }

    private static void drawFull(GuiGraphicsExtractor graphics, Font font, Bridge.@Nullable NowPlaying now, int width, int accent, float alpha) {
        int left = PAD + 2;
        if (PlayerConfig.SHOW_COVER.get()) {
            drawCover(graphics, left, PAD, COVER_SIZE, alpha);
            left += COVER_SIZE + PAD;
        }
        int textWidth = width - left - PAD;
        int text = color(TEXT, alpha), dim = color(TEXT_DIM, alpha);
        if (now == null) {
            graphics.text(font, fit(font, idleText(), textWidth), left, PAD + 3, dim, false);
            return;
        }
        graphics.text(font, fit(font, now.title(), textWidth), left, PAD, text, false);
        String artist = now.artist().isEmpty() ? now.player() : now.artist();
        graphics.text(font, fit(font, artist, textWidth), left, PAD + 11, dim, false);

        if (!PlayerConfig.SHOW_PROGRESS.get()) return;
        long position = now.positionNow();
        if (position >= 0 && now.lengthMs() > 0) {
            String elapsed = time(position), total = time(now.lengthMs());
            graphics.pose().pushMatrix();
            graphics.pose().translate(left, PAD + 22);
            graphics.pose().scale(0.75f, 0.75f);
            graphics.text(font, elapsed, 0, 0, dim, false);
            graphics.text(font, total, (int) (textWidth / 0.75f) - font.width(total), 0, dim, false);
            graphics.pose().popMatrix();
            int barY = PAD + 31;
            graphics.fill(left, barY, left + textWidth, barY + 2, color(TRACK, alpha));
            int done = (int) (textWidth * Math.min(1.0, position / (double) now.lengthMs()));
            graphics.fill(left, barY, left + done, barY + 2, accent);
        }
    }

    private static int compactWidth(Font font, Bridge.@Nullable NowPlaying now) {
        int text = Math.min(PlayerConfig.PANEL_WIDTH.get() - 20, font.width(compactText(now)));
        return Math.max(80, PAD * 2 + 12 + text);
    }

    private static String idleText() {
        return Component.translatable(Bridge.connected() ? "effortplayer.nothing" : "effortplayer.noLauncher").getString();
    }

    private static String compactText(Bridge.@Nullable NowPlaying now) {
        if (now == null) return idleText();
        return now.artist().isEmpty() ? now.title() : now.title() + " — " + now.artist();
    }

    private static void drawCompact(GuiGraphicsExtractor graphics, Font font, Bridge.@Nullable NowPlaying now, int width, int accent, float alpha) {
        int left = PAD + 2;
        int dim = color(TEXT_DIM, alpha);
        String mark = now == null ? "■" : now.playing() ? "▶" : "Ⅱ";
        graphics.text(font, mark, left, 4, now != null && now.playing() ? accent : dim, false);
        graphics.text(font, fit(font, compactText(now), width - left - 10 - PAD), left + 10, 4,
            now == null ? dim : color(TEXT, alpha), false);
        if (now != null && PlayerConfig.SHOW_PROGRESS.get() && now.lengthMs() > 0 && now.positionNow() >= 0) {
            int done = (int) ((width - 2) * Math.min(1.0, now.positionNow() / (double) now.lengthMs()));
            graphics.fill(2, COMPACT_HEIGHT - 1, 2 + done, COMPACT_HEIGHT, accent);
        }
    }

    private static void drawCover(GuiGraphicsExtractor graphics, int x, int y, int size, float alpha) {
        Bridge.Art art = Bridge.art();
        if (art == null) {
            graphics.fill(x, y, x + size, y + size, color(TRACK, alpha));
            graphics.text(Minecraft.getInstance().font, "♪", x + size / 2 - 3, y + size / 2 - 4, color(TEXT_DIM, alpha), false);
            return;
        }
        if (!art.key().equals(coverKey)) {
            upload(art);
        }
        int side = Bridge.artSize();
        graphics.blit(RenderPipelines.GUI_TEXTURED, COVER, x, y, 0, 0, size, size, side, side, side, side, color(0xFFFFFF, alpha));
    }

    /** Новая обложка — в текстуру. Здесь, в рисующем потоке: только он трогает видеокарту. */
    private static void upload(Bridge.Art art) {
        int side = Bridge.artSize();
        NativeImage image = new NativeImage(side, side, false);
        int[] pixels = art.argb();
        for (int y = 0; y < side; y++) {
            for (int x = 0; x < side; x++) {
                image.setPixel(x, y, pixels[y * side + x]);
            }
        }
        if (coverTexture != null) {
            Minecraft.getInstance().getTextureManager().release(COVER);
        }
        coverTexture = new DynamicTexture(() -> "effortplayer cover", image);
        Minecraft.getInstance().getTextureManager().register(COVER, coverTexture);
        coverKey = art.key();
    }

    /** 0xRRGGBB и прозрачность 0–1 → ARGB. */
    private static int color(int rgb, float alpha) {
        return Math.round(Math.max(0, Math.min(1, alpha)) * 255) << 24 | (rgb & 0xFFFFFF);
    }

    /** Строка, обрезанная по ширине, с многоточием, если не влезла. */
    private static String fit(Font font, String text, int width) {
        if (font.width(text) <= width) return text;
        return font.plainSubstrByWidth(text, Math.max(0, width - font.width("…"))) + "…";
    }

    private static String time(long ms) {
        long seconds = ms / 1000;
        return seconds / 60 + ":" + String.format("%02d", seconds % 60);
    }
}
