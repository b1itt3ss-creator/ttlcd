# Protocolo USB do LCD Thermaltake (TT LCD Screen)

[English](PROTOCOL.md) · **Português**

Engenharia reversa do **TT LCD Screen 1.3.9** (Windows) com um painel
**Thermaltake TH360 V3 Ultra** (o app chama de `water-cooling-single-panel`; USB `264a:2348`, 720×720, firmware V1.0.6, SDK V1.2.7, hardware V2.0). É o único aparelho em que foi testado.

## Fontes da evidência

| O quê | Como foi obtido |
|---|---|
| Arquitetura do app | `resources/app.asar` extraído: Electron 25.9.7; processo principal compilado em bytecode V8 (`out/main/index.jsc`, bytenode). Strings do bytecode extraídas. |
| Mensagens de controle | Log de debug do próprio app (`%APPDATA%\tt_lcd_screen\logs\*.log`), que registra cada frame enviado/recebido em hex e decodificado. |
| Envio de imagem | Frida anexado ao processo principal, interceptando `WriteFile` (≈2.170 reports/s de 1025 bytes). |
| Byte-stuffing | Leitura direta da resposta do dispositivo com node-hid (o log do app mostra os dados já sem escape). |
| Validação | `test/protocol.test.js`: os frames gerados por esta implementação são **idênticos byte a byte** aos capturados do app original; o painel real aceitou todos os comandos. |

O transporte de imagem do app fica no addon nativo Rust `node-by-addons`
(`src/protocol/file/mod.rs`, `src/protocol/low/frame_tlv.rs`, função `HHidDevice.writeBufferFile`).

## Transporte

* Interface HID única, usage page `0xFF00`, usage `0x01`, sem report IDs.
* **Saída**: reports de 1024 bytes. Com hidapi/hidraw escreve-se `00` (report ID) + 1024 bytes.
  Frames menores são completados com zeros.
* **Entrada**: reports de 1024 bytes com respostas de controle, completadas com zeros.

## 1. Frames de controle (`0x5A`)

```
5A | esc( LEN_hi LEN_lo | DADOS | CKSUM ) | 5A
```

* `LEN` = tamanho total do frame **sem escape** = `len(DADOS) + 5` (u16 big-endian).
* `CKSUM` = soma de todos os bytes sem escape de `LEN_hi` até o último byte de `DADOS`, `& 0xFF`.
* `esc()` = byte-stuffing: `5A → 5B 01`, `5B → 5B 02`. Ex.: o serial `BYZL…` chega como `42 59 5B 01 4C`.
* Um frame pode ocupar mais de um report.

### Requisição (texto tipo HTTP)

```
POST <cmd> 1\r\n
SeqNumber=<n>\r\n
Date=<unix ms>\r\n
[ContentType=json\r\n
ContentLength=<bytes do corpo>\r\n]
\r\n
[<corpo JSON>]
```

### Resposta

```
1 <código>\r\n
AckNumber=<SeqNumber+1>\r\n
[ContentType=json\r\nContentLength=<n>\r\n]
\r\n
[<corpo JSON>]
```

O código é `200` para sucesso e `400` quando o comando é rejeitado (por exemplo, `realtimeDisplay` enquanto a tela ainda acorda).
O dispositivo às vezes repete a mesma resposta; associe-a pelo `AckNumber`.

### Comandos

| cmd | corpo | efeito / observação |
|---|---|---|
| `conn` | — | Handshake. A resposta traz as propriedades (abaixo). |
| `realtimeDisplay` | `{"enable":true\|false}` | Entra/sai do modo de imagem em tempo real. Após um `resume`, responde 400 por ~5 s; repetir a cada 1 s. |
| `brightness` | `{"value":0..100}` | Brilho. |
| `rotate` | `{"degree":0\|90\|180\|270}` | Rotação feita pelo próprio painel. |
| `power` | `{"event":"resume"\|"suspend"\|"shutdown"}` | `suspend` apaga o painel (brilho passa a 0); `resume` reacende (brilho 100, `bootFinish` 0 enquanto reinicia a tela). |

Nomes de comando que aparecem no app, mas cujo formato não foi observado: `recovery`, `sysinfoDisplay`,
`fanLCDSet`, `mediaDelete`, `config`, `factoryTest`. Há também upload de arquivos (cabeçalhos
`FileName`, `FileBlockId`, `FileSize`, `ContentRange`, `Counter`, `Option`) usado para mídia e firmware.

### Propriedades (`conn`)

```json
{"OS":"Linux","version":{"app":"V1.0.6","firmware":"V1.0.6","sdk":"V1.2.7","hardware":"V2.0"},
 "space":78700,"brightness":100,"degree":0,"sn":"BYZL…","osdState":0,"mode":0,"logo":1,
 "timeout":5,"bootFinish":1,"background":[],"displayInSleep":0,"presetThemeId":0,"sleepClockId":0}
```

`brightness: 0` indica painel dormindo. O app então manda `power resume` antes de `realtimeDisplay`.

## 2. Blocos de imagem em tempo real (`0x5C`)

Depois de `realtimeDisplay {"enable":true}`, cada imagem é um **JPEG 720×720** (baseline, 4:2:0;
o app gera ~35–40 KB) fatiado em blocos de até 1000 bytes. Um report por bloco
(offsets relativos aos 1024 bytes após o report ID):

| off | tam | campo |
|---|---|---|
| 0 | 1 | `5C` |
| 1 | 2 | LEN (u16 BE) = bytes válidos após este campo = `dados + 21` (cheio: `03 FD`) |
| 3 | 1 | `unix_time_segundos & 0xFF` (muda 1×/s) |
| 4 | 2 | total de blocos da imagem (u16 BE) |
| 6 | 2 | índice do bloco, base 0 (u16 BE) |
| 8 | 1 | `01` (tipo: tempo real) |
| 9 | 15 | zeros |
| 24 | ≤1000 | dados JPEG (sem escape, sem checksum) |

O resto do report é zerado. O dispositivo não confirma blocos. O app original reenvia o quadro
continuamente (~60 quadros/s, muitos repetidos). Esta implementação reenvia o último quadro pelo menos 1×/s.

## Sequência usada pelo app (e por esta implementação)

1. Abrir o HID e mandar `conn`.
2. Se `brightness == 0` (ou `bootFinish == 0`): mandar `power {"event":"resume"}`.
3. Mandar `realtimeDisplay {"enable":true}`, repetindo a cada 1 s enquanto vier 400.
4. Opcional: `brightness`, `rotate`.
5. Transmitir os blocos de JPEG.
6. Ao sair: `realtimeDisplay {"enable":false}`. Na suspensão do sistema: `power suspend`.

O dispositivo pode reiniciar e reenumerar no USB (por exemplo, depois de um `resume` com tela travada).
Basta reabrir e repetir a sequência.

## Desempenho medido

* Enviar um quadro de 40 KB (40 reports) leva ≈ 9–11 ms no USB, o que daria ~90 quadros/s no máximo.
* O painel não tem vsync no protocolo, então movimento rápido pode "rasgar". A 60 fps o efeito cai bastante.

## Outros produtos

Tabela de PIDs do app (vendor `264a`): `2347`, `2348`, `234c`, `234d`, `2350`, `2351`. Também há
painéis que usam ADB (`0x18D1`, Android) e porta serial. Só o `2348` foi verificado.
