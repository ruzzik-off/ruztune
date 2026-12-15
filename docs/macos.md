# RuzTune для macOS

Универсальная сборка **RuzTune** работает нативно на **Apple Silicon (M1 / M2 / M3 / M4)** и **Intel Mac** (macOS 12.0 и новее).

## Установка

1. Скачайте `RuzTune_*_universal.dmg` (или `RuzTune-macos-universal.zip`) со страницы [Releases](https://github.com/ruzzik-off/ruztune/releases/latest) или с [сайта RuzTune](https://ruzzik-off.github.io/ruztune/#download).
2. Откройте `.dmg` и перетащите `RuzTune.app` в папку **Программы** (`/Applications`).
3. Так как сборка подписана локально (без платного Apple Developer ID), при первом запуске macOS может показать предупреждение Gatekeeper («файл повреждён» или «неизвестный разработчик»). Чтобы разрешить запуск, выполните в Терминале одну команду:

```bash
xattr -cr /Applications/RuzTune.app
```

После этого открывайте **RuzTune** как обычное приложение macOS.

## Управление

- **Полноэкранный режим:** `Option + Enter`
- **Мини-плеер HUD поверх окон:** зажмите `H + J` на 1 секунду
- **Системный трей:** управление плеером и быстрый показ окна из строки меню macOS
