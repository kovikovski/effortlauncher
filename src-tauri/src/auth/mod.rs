//! Вход через Microsoft — единственный способ войти (см. жёсткие правила в CLAUDE.md).
//!
//! Заглушка, этап 3. Будущая цепочка:
//! Microsoft OAuth (PKCE или device code, только свой Azure Client ID)
//! → Xbox Live → XSTS → токен Minecraft → `/entitlements/mcstore` → профиль.
//! Игры нет — запускаем официальный демо-режим. Токены лежат в системном keyring.
