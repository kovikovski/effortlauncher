package dev.effortlauncher.player;

import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.jspecify.annotations.Nullable;

/**
 * Плеер на экране игры — в духе лаунчера: тёмная плашка, тонкая рамка, акцентная полоска
 * слева, моноширинная простота. Две раскладки ({@link PlayerConfig.Style}): полная (обложка,
 * название, исполнитель, время и прогресс, визуализатор под плашкой) и компактная (одна
 * строка). Размер, место, прозрачность и что показывать — из {@link PlayerConfig}.
 */
public final class Hud {
    private static final Identifier COVER = Identifier.fromNamespaceAndPath(EffortPlayer.MODID, "cover");

    private static final int FULL_WIDTH = 176;
    private static final int PAD = 5;
    private static final int COVER_SIZE = 34;
    private static final int COMPACT_HEIGHT = 15;
    private static final int VISUALIZER_HEIGHT = 12;

    private static final int TEXT = 0xFFE8E8E8;
    private static final int TEXT_DIM = 0xFF8C8C8C;
    private static final int BORDER = 0xFF262626;
    private static final int TRACK = 0xFF2A2A2A;

    private static @Nullable String coverKey;
    private static @Nullable DynamicTexture coverTexture;

    private Hud() {}

    /** Слой HUD: рисуется поверх игры каждый кадр. */
    public static void extract(GuiGraphicsExtractor graphics, DeltaTracker delta) {
        Minecraft minecraft = Minecraft.getInstance();
        // Спрятанный по F1 интерфейс игра не рисует вовсе — этот слой тоже.
        if (!PlayerConfig.ENABLED.get()) {
            Bridge.wantBars(0);
            return;
        }
        if (PlayerConfig.HIDE_IN_SCREENS.get() && minecraft.gui.screen() != null) {
            Bridge.wantBars(0);
            return;
        }
        draw(graphics, false);
    }

    /**
     * Рисует плеер на своём месте. {@code preview} — на экране настроек: виден всегда, даже
     * если сейчас ничего не играет, чтобы было что настраивать.
     */
    public static void draw(GuiGraphicsExtractor graphics, boolean preview) {
        Minecraft minecraft = Minecraft.getInstance();
        Font font = minecraft.font;
        Bridge.NowPlaying now = Bridge.nowPlaying();

        boolean visible = switch (PlayerConfig.AUTO_HIDE.get()) {
            case NEVER -> true;
            case NOTHING_PLAYING -> now != null;
            case PAUSED -> now != null && now.playing();
        };
        if (!visible && !preview) {
            Bridge.wantBars(0);
            return;
        }

        boolean full = PlayerConfig.STYLE.get() == PlayerConfig.Style.FULL;
        boolean visualizer = PlayerConfig.SHOW_VISUALIZER.get();
        int perChannel = PlayerConfig.VISUALIZER_BARS.get();
        Bridge.wantBars(visualizer && now != null && now.playing() ? perChannel : 0);

        int width = full ? FULL_WIDTH : compactWidth(font, now);
        int panel = full ? fullHeight() : COMPACT_HEIGHT;
        int height = panel + (visualizer && full ? VISUALIZER_HEIGHT + 2 : 0);

        float scale = PlayerConfig.SCALE.get() / 100f;
        PlayerConfig.Anchor anchor = PlayerConfig.ANCHOR.get();
        int screenW = graphics.guiWidth(), screenH = graphics.guiHeight();
        float drawnW = width * scale, drawnH = height * scale;
        float x = anchor.center()
            ? (screenW - drawnW) / 2f
            : anchor.right() ? screenW - drawnW - PlayerConfig.OFFSET_X.get() : PlayerConfig.OFFSET_X.get();
        float y = anchor.bottom() ? screenH - drawnH - PlayerConfig.OFFSET_Y.get() : PlayerConfig.OFFSET_Y.get();

        graphics.pose().pushMatrix();
        graphics.pose().translate(Math.round(x), Math.round(y));
        graphics.pose().scale(scale, scale);
        int accent = 0xFF000000 | PlayerConfig.accent();
        int background = (PlayerConfig.OPACITY.get() * 255 / 100) << 24 | 0x0A0A0A;

        graphics.fill(0, 0, width, panel, background);
        graphics.outline(0, 0, width, panel, BORDER);
        // Акцентная полоска слева — горит, пока играет.
        graphics.fill(0, 0, 2, panel, now != null && now.playing() ? accent : BORDER);

        if (full) {
            drawFull(graphics, font, now, width, accent);
            if (visualizer) {
                drawBars(graphics, 0, panel + 2, width, VISUALIZER_HEIGHT, accent, background);
            }
        } else {
            drawCompact(graphics, font, now, width, accent);
        }
        graphics.pose().popMatrix();
    }

    private static int fullHeight() {
        return PlayerConfig.SHOW_COVER.get() ? COVER_SIZE + PAD * 2 : (PlayerConfig.SHOW_PROGRESS.get() ? 42 : 30);
    }

    private static void drawFull(GuiGraphicsExtractor graphics, Font font, Bridge.@Nullable NowPlaying now, int width, int accent) {
        int left = PAD + 2;
        if (PlayerConfig.SHOW_COVER.get()) {
            drawCover(graphics, left, PAD, COVER_SIZE);
            left += COVER_SIZE + PAD;
        }
        int textWidth = width - left - PAD;
        if (now == null) {
            String text = Component.translatable(Bridge.connected()
                ? "effortplayer.nothing" : "effortplayer.noLauncher").getString();
            graphics.text(font, fit(font, text, textWidth), left, PAD + 3, TEXT_DIM, false);
            return;
        }
        graphics.text(font, fit(font, now.title(), textWidth), left, PAD, TEXT, false);
        String artist = now.artist().isEmpty() ? now.player() : now.artist();
        graphics.text(font, fit(font, artist, textWidth), left, PAD + 11, TEXT_DIM, false);

        if (PlayerConfig.SHOW_PROGRESS.get()) {
            long position = now.positionNow();
            int barY = PAD + 31;
            if (position >= 0 && now.lengthMs() > 0) {
                String elapsed = time(position), total = time(now.lengthMs());
                graphics.pose().pushMatrix();
                graphics.pose().translate(left, PAD + 22);
                graphics.pose().scale(0.75f, 0.75f);
                graphics.text(font, elapsed, 0, 0, TEXT_DIM, false);
                int totalX = (int) (textWidth / 0.75f) - font.width(total);
                graphics.text(font, total, totalX, 0, TEXT_DIM, false);
                graphics.pose().popMatrix();
                graphics.fill(left, barY, left + textWidth, barY + 2, TRACK);
                int done = (int) (textWidth * Math.min(1.0, position / (double) now.lengthMs()));
                graphics.fill(left, barY, left + done, barY + 2, accent);
            } else if (!now.player().isEmpty()) {
                graphics.pose().pushMatrix();
                graphics.pose().translate(left, PAD + 22);
                graphics.pose().scale(0.75f, 0.75f);
                graphics.text(font, fit(font, now.player(), (int) (textWidth / 0.75f)), 0, 0, TEXT_DIM, false);
                graphics.pose().popMatrix();
            }
        }
    }

    private static int compactWidth(Font font, Bridge.@Nullable NowPlaying now) {
        int bars = PlayerConfig.SHOW_VISUALIZER.get() ? PlayerConfig.VISUALIZER_BARS.get() * 2 * 2 + 6 : 0;
        int text = Math.min(200, font.width(compactText(now)));
        return Math.max(80, PAD * 2 + 2 + 10 + text + bars);
    }

    private static String compactText(Bridge.@Nullable NowPlaying now) {
        if (now == null) {
            return Component.translatable(Bridge.connected() ? "effortplayer.nothing" : "effortplayer.noLauncher").getString();
        }
        return now.artist().isEmpty() ? now.title() : now.title() + " — " + now.artist();
    }

    private static void drawCompact(GuiGraphicsExtractor graphics, Font font, Bridge.@Nullable NowPlaying now, int width, int accent) {
        int left = PAD + 2;
        boolean visualizer = PlayerConfig.SHOW_VISUALIZER.get();
        int barsWidth = visualizer ? PlayerConfig.VISUALIZER_BARS.get() * 2 * 2 + 6 : 0;
        String mark = now == null ? "■" : now.playing() ? "▶" : "Ⅱ";
        graphics.text(font, mark, left, 4, now != null && now.playing() ? accent : TEXT_DIM, false);
        int textWidth = width - left - 10 - PAD - barsWidth;
        graphics.text(font, fit(font, compactText(now), textWidth), left + 10, 4, now == null ? TEXT_DIM : TEXT, false);
        if (visualizer) {
            drawBars(graphics, width - PAD - barsWidth + 6, 3, barsWidth - 6, COMPACT_HEIGHT - 6, accent, 0);
        }
        if (now != null && PlayerConfig.SHOW_PROGRESS.get() && now.lengthMs() > 0 && now.positionNow() >= 0) {
            int done = (int) ((width - 2) * Math.min(1.0, now.positionNow() / (double) now.lengthMs()));
            graphics.fill(2, COMPACT_HEIGHT - 1, 2 + done, COMPACT_HEIGHT, accent);
        }
    }

    /** Полоски: левый канал зеркально к центру, правый от центра — как в лаунчере. */
    private static void drawBars(GuiGraphicsExtractor graphics, int x, int y, int width, int height, int accent, int background) {
        int[] levels = Bridge.bars();
        int perChannel = PlayerConfig.VISUALIZER_BARS.get();
        if (background != 0) {
            graphics.fill(x, y, x + width, y + height, background);
        }
        int count = perChannel * 2;
        float step = width / (float) count;
        int barWidth = Math.max(1, Math.round(step) - 1);
        for (int i = 0; i < count; i++) {
            // Слева — левый канал от высоких частот к низким, справа — правый от низких к высоким.
            int index = i < perChannel ? perChannel - 1 - i : i;
            int level = index < levels.length ? levels[index] : 0;
            int h = Math.max(1, level * height / 100);
            int bx = x + Math.round(i * step);
            int color = level > 0 ? accent : TRACK;
            graphics.fill(bx, y + height - h, bx + barWidth, y + height, color);
        }
    }

    private static void drawCover(GuiGraphicsExtractor graphics, int x, int y, int size) {
        Bridge.Art art = Bridge.art();
        if (art == null) {
            graphics.fill(x, y, x + size, y + size, TRACK);
            graphics.text(Minecraft.getInstance().font, "♪", x + size / 2 - 3, y + size / 2 - 4, TEXT_DIM, false);
            return;
        }
        if (!art.key().equals(coverKey)) {
            upload(art);
        }
        graphics.blit(COVER, x, y, x + size, y + size, 0f, 1f, 0f, 1f);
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
