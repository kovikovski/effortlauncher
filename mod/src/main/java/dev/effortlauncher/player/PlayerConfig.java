package dev.effortlauncher.player;

import net.minecraftforge.common.ForgeConfigSpec;

/**
 * Настройки плеера — файл {@code config/effortplayer-client.toml} в папке игры. Меняются на
 * экране настроек мода (клавиша K, или Моды → effortlauncher player → Настроить).
 *
 * <p>Место панели и визуализатора хранится долями экрана (0–1000 по каждой оси, от левого
 * или верхнего края до правого или нижнего): так они не уезжают при смене разрешения и
 * масштаба интерфейса.
 */
public final class PlayerConfig {
    /** Когда плеер прятать. */
    public enum AutoHide {
        /** Всегда виден, даже если ничего не играет. */
        NEVER,
        /** Ничего не играет — не виден. */
        NOTHING_PLAYING,
        /** Не виден и на паузе. */
        PAUSED
    }

    /** Панель: всё сразу или одной строкой. */
    public enum Style {
        FULL, COMPACT
    }

    /** Как рисовать визуализатор. */
    public enum VisualizerStyle {
        /** Тонкие столбики. */
        BARS,
        /** Плавная залитая волна. */
        WAVE,
        /** Одна линия по верху волны. */
        LINE
    }

    /** Как раскладывать частоты. */
    public enum VisualizerLayout {
        /** Басы в центре, левый канал — влево, правый — вправо (как в лаунчере). */
        MIRROR,
        /** Слева басы, справа высокие; каналы усреднены. */
        MONO
    }

    /** Чем красить визуализатор. */
    public enum VisualizerColor {
        ACCENT,
        /** Акцент внизу, к верху — прозрачнее. */
        GRADIENT,
        WHITE
    }

    private static final ForgeConfigSpec.Builder BUILDER = new ForgeConfigSpec.Builder();

    // --- Общее ---

    public static final ForgeConfigSpec.BooleanValue ENABLED = BUILDER
        .comment("Показывать плеер в игре")
        .define("enabled", true);
    public static final ForgeConfigSpec.EnumValue<AutoHide> AUTO_HIDE = BUILDER
        .comment("Когда прятать: NEVER, NOTHING_PLAYING, PAUSED")
        .defineEnum("autoHide", AutoHide.NOTHING_PLAYING);
    public static final ForgeConfigSpec.BooleanValue HIDE_IN_SCREENS = BUILDER
        .comment("Прятать, когда открыт инвентарь, чат или меню")
        .define("hideInScreens", false);
    public static final ForgeConfigSpec.BooleanValue LAUNCHER_ACCENT = BUILDER
        .comment("Цвет акцента — как в лаунчере (иначе — accent ниже)")
        .define("launcherAccent", true);
    public static final ForgeConfigSpec.ConfigValue<String> ACCENT = BUILDER
        .comment("Свой цвет акцента, #rrggbb")
        .define("accent", "#4ee38a", value -> value instanceof String text && parseColor(text) >= 0);

    // --- Панель ---

    public static final ForgeConfigSpec.EnumValue<Style> STYLE = BUILDER
        .comment("FULL — обложка, название, исполнитель, прогресс; COMPACT — одна строка")
        .defineEnum("panel.style", Style.FULL);
    public static final ForgeConfigSpec.IntValue PANEL_X = BUILDER
        .comment("Где панель по горизонтали: 0 — у левого края, 1000 — у правого")
        .defineInRange("panel.x", 1000, 0, 1000);
    public static final ForgeConfigSpec.IntValue PANEL_Y = BUILDER
        .comment("Где панель по вертикали: 0 — у верхнего края, 1000 — у нижнего")
        .defineInRange("panel.y", 0, 0, 1000);
    public static final ForgeConfigSpec.IntValue PANEL_WIDTH = BUILDER
        .comment("Ширина панели, точки интерфейса")
        .defineInRange("panel.width", 176, 110, 320);
    public static final ForgeConfigSpec.IntValue SCALE = BUILDER
        .comment("Размер панели, %")
        .defineInRange("panel.scale", 100, 50, 200);
    public static final ForgeConfigSpec.IntValue OPACITY = BUILDER
        .comment("Непрозрачность фона панели, %")
        .defineInRange("panel.opacity", 75, 0, 100);
    public static final ForgeConfigSpec.BooleanValue BORDER = BUILDER
        .comment("Рамка вокруг панели")
        .define("panel.border", true);
    public static final ForgeConfigSpec.BooleanValue STRIPE = BUILDER
        .comment("Акцентная полоска слева, пока играет")
        .define("panel.stripe", true);
    public static final ForgeConfigSpec.BooleanValue SHOW_COVER = BUILDER
        .comment("Обложка")
        .define("panel.cover", true);
    public static final ForgeConfigSpec.BooleanValue SHOW_PROGRESS = BUILDER
        .comment("Полоса прогресса и время")
        .define("panel.progress", true);

    // --- Визуализатор ---

    public static final ForgeConfigSpec.BooleanValue SHOW_VISUALIZER = BUILDER
        .comment("Визуализатор: спектр того, что звучит в системе")
        .define("visualizer.enabled", true);
    public static final ForgeConfigSpec.BooleanValue VIS_ATTACHED = BUILDER
        .comment("Прилеплен к панели (под ней, той же ширины) или стоит отдельно")
        .define("visualizer.attached", true);
    public static final ForgeConfigSpec.IntValue VIS_X = BUILDER
        .comment("Где визуализатор по горизонтали, если отдельно: 0–1000")
        .defineInRange("visualizer.x", 500, 0, 1000);
    public static final ForgeConfigSpec.IntValue VIS_Y = BUILDER
        .comment("Где визуализатор по вертикали, если отдельно: 0–1000")
        .defineInRange("visualizer.y", 1000, 0, 1000);
    public static final ForgeConfigSpec.IntValue VIS_WIDTH = BUILDER
        .comment("Ширина визуализатора, если отдельно, точки интерфейса")
        .defineInRange("visualizer.width", 200, 40, 480);
    public static final ForgeConfigSpec.IntValue VIS_HEIGHT = BUILDER
        .comment("Высота визуализатора, точки интерфейса")
        .defineInRange("visualizer.height", 16, 4, 96);
    public static final ForgeConfigSpec.EnumValue<VisualizerStyle> VIS_STYLE = BUILDER
        .comment("BARS — столбики, WAVE — волна, LINE — линия")
        .defineEnum("visualizer.style", VisualizerStyle.BARS);
    public static final ForgeConfigSpec.EnumValue<VisualizerLayout> VIS_LAYOUT = BUILDER
        .comment("MIRROR — басы в центре (каналы по сторонам), MONO — басы слева")
        .defineEnum("visualizer.layout", VisualizerLayout.MIRROR);
    public static final ForgeConfigSpec.IntValue VISUALIZER_BARS = BUILDER
        .comment("Полос на канал")
        .defineInRange("visualizer.bars", 24, 4, 64);
    public static final ForgeConfigSpec.IntValue VIS_GAP = BUILDER
        .comment("Промежуток между столбиками, % от ширины столбика")
        .defineInRange("visualizer.gap", 35, 0, 80);
    public static final ForgeConfigSpec.IntValue VIS_SMOOTH = BUILDER
        .comment("Плавность: 0 — как есть, 90 — очень мягко")
        .defineInRange("visualizer.smoothing", 50, 0, 90);
    public static final ForgeConfigSpec.EnumValue<VisualizerColor> VIS_COLOR = BUILDER
        .comment("ACCENT, GRADIENT, WHITE")
        .defineEnum("visualizer.color", VisualizerColor.GRADIENT);
    public static final ForgeConfigSpec.IntValue VIS_OPACITY = BUILDER
        .comment("Непрозрачность визуализатора, %")
        .defineInRange("visualizer.opacity", 90, 10, 100);
    public static final ForgeConfigSpec.BooleanValue VIS_BACKGROUND = BUILDER
        .comment("Фон под визуализатором (как у панели)")
        .define("visualizer.background", false);

    public static final ForgeConfigSpec SPEC = BUILDER.build();

    private PlayerConfig() {}

    /** Цвет акцента без прозрачности (0xRRGGBB). */
    public static int accent() {
        if (LAUNCHER_ACCENT.get()) {
            int launcher = parseColor(System.getProperty("effortlauncher.accent", ""));
            if (launcher >= 0) return launcher;
        }
        int own = parseColor(ACCENT.get());
        return own >= 0 ? own : 0x4EE38A;
    }

    /** «#rrggbb» → 0xRRGGBB; не цвет — -1. */
    public static int parseColor(String text) {
        String hex = text.startsWith("#") ? text.substring(1) : text;
        if (hex.length() != 6) return -1;
        try {
            return Integer.parseInt(hex, 16);
        } catch (NumberFormatException err) {
            return -1;
        }
    }
}
