package dev.effortlauncher.player;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.AccessibilityOnboardingScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.resources.Identifier;
import net.minecraftforge.client.ConfigScreenHandler;
import net.minecraftforge.client.event.AddGuiOverlayLayersEvent;
import net.minecraftforge.client.event.RegisterKeyMappingsEvent;
import net.minecraftforge.event.TickEvent;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.config.ModConfig;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;

/**
 * Мод «плеер в игре» для effortlauncher: что играет в системе — поверх игры, с кнопками на
 * клавишах и своими настройками. Только клиент (см. mods.toml): серверу он не нужен.
 */
@Mod(EffortPlayer.MODID)
public final class EffortPlayer {
    public static final String MODID = "effortplayer";
    /** Для проверки без рук (smoke-тест лаунчера): открыть настройки, как только покажется меню. */
    private static boolean openSettingsOnTitle = Boolean.getBoolean("effortplayer.debug.openSettings");

    public EffortPlayer(FMLJavaModLoadingContext context) {
        context.registerConfig(ModConfig.Type.CLIENT, PlayerConfig.SPEC);
        // «Настроить» в списке модов открывает наш экран.
        context.registerExtensionPoint(ConfigScreenHandler.ConfigScreenFactory.class,
            () -> new ConfigScreenHandler.ConfigScreenFactory(SettingsScreen::new));

        RegisterKeyMappingsEvent.BUS.addListener(Keys::register);
        TickEvent.ClientTickEvent.Post.BUS.addListener(event -> {
            Keys.tick();
            Minecraft minecraft = Minecraft.getInstance();
            // Первый запуск начинается с экрана приветствия, а не с меню — годится и он.
            var screen = minecraft.gui.screen();
            if (openSettingsOnTitle
                && (screen instanceof TitleScreen || screen instanceof AccessibilityOnboardingScreen)) {
                openSettingsOnTitle = false;
                minecraft.gui.setScreen(new SettingsScreen(screen));
            }
        });
        // Свой слой поверх всего HUD.
        AddGuiOverlayLayersEvent.BUS.addListener(event -> event.getLayeredDraw()
            .add(Identifier.fromNamespaceAndPath(MODID, "player"), Hud::extract));

        Bridge.start();
    }
}
