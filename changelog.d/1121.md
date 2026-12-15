---
section: fixes
---

- **Renderer browser tests survive Windows refusing a loopback connection** (#PR). On Windows Server 2025 and Windows 11, Chromium sometimes can't connect to the local stage server (`net::ERR_NO_BUFFER_SPACE`, though ports are free), so the stage page or a renderer's document never arrived and the test failed, usually with "The renderer did not become ready within 10 seconds". When a load or a batch of checks fails after one of the page's requests met that error, `openStage` and `checkScenario` (and so `expectScenarioToPass`) now run it once more in a fresh stage page and note the retry on the test; any other failure still fails at once.
