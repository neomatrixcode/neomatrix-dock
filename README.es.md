<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

<h1 align="center">neomatrix-dock</h1>

<p align="center">
  <b>Dock, menú Inicio y widgets nativos para Windows 10 y 11, en un solo programa hecho en Rust.</b><br>
  Tus aplicaciones, tu música, la carga del equipo y tu día, en una cápsula que toma los colores de tu fondo de escritorio.
</p>

<p align="center">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-2b7a78?labelColor=232326"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10_%7C_11-2b7a78?labelColor=232326">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-native-c0392b?labelColor=232326&logo=rust&logoColor=white">
  <img alt="No Electron, no WebView" src="https://img.shields.io/badge/UI-no_Electron,_no_WebView-2b7a78?labelColor=232326">
  <a href="https://github.com/sponsors/neomatrixcode"><img alt="Sponsor neomatrixcode" src="https://img.shields.io/badge/Sponsor-EA4AAA?logo=githubsponsors&logoColor=white"></a>
</p>

<img alt="Escritorio de Windows con neomatrix-dock: menú Inicio con grupos y categorías sobre un Dock con widgets" src="docs/neomatrix-dock/start-desktop.jpg" width="100%">

> [!NOTE]
> **Basado en [RustyFiles](https://github.com/gelenmedya/rustyfiles)**, de Özer Güzel y sus colaboradores (MIT). El gestor de archivos, el Dock original y el motor
> gráfico son obra suya; más abajo está [lo que añade este proyecto](#qué-es-nuevo-y-qué-viene-de-rustyfiles). Es un proyecto
> independiente, sin relación con RustyFiles ni respaldo suyo.

## Por qué existe

Para tener Windows a tu gusto sueles juntar varias herramientas: una redondea la barra, otra centra los iconos, otra cambia el aviso de volumen,
otra pone un dock y otra los widgets. Tres de las más conocidas (**ModernFlyouts, RoundedTB y TaskbarX**) ya están archivadas.

neomatrix-dock reúne esas tareas en un programa nativo, con una sola página de ajustes.

| | |
|---|---|
| **63–71 MB** | de RAM para el Dock, la isla, el menú Inicio y los widgets juntos |
| **8–16 ms por segundo** | de procesador con el Dock a la vista y música sonando: alrededor del 1 % de un núcleo |
| **0 hilos, 0 temporizadores** | para un widget apagado |

<sub>Medido en un equipo: Ryzen 5 3600, RTX 4060, Windows 10 22H2, 2560×1440, en muestras de 20 a 30 segundos. La RAM es la privada en uso, con la ventana de archivos
cerrada y su índice de nombres apagado (ambos consumen aparte). En otros equipos variará.</sub>

## Un menú Inicio tuyo

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Aplicaciones ancladas en cuatro grupos" src="docs/neomatrix-dock/start-groups.jpg" width="100%"><br><sub><b>Grupos con tus nombres.</b> Arrastra para ordenar; suelta una aplicación sobre otra y tendrás una carpeta.</sub></td>
    <td width="50%" valign="top"><img alt="Categoría Gráficos y diseño" src="docs/neomatrix-dock/start-category.jpg" width="100%"><br><sub><b>Todo ya clasificado</b> en siete categorías automáticas. Para corregir una, arrastra la aplicación.</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Búsqueda de Sublime Text" src="docs/neomatrix-dock/start-search.jpg" width="100%"><br><sub><b>Búsqueda sin resultados web:</b> aplicaciones y ajustes, con sus acciones al lado; archivos también, si activas el índice de nombres.</sub></td>
    <td width="50%" valign="top"><img alt="Una operación resuelta en la búsqueda" src="docs/neomatrix-dock/start-calculator.jpg" width="100%"><br><sub><b>Escribe una operación</b> y Entrar copia el resultado.</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="Herramientas de Windows" src="docs/neomatrix-dock/start-commands.jpg" width="100%"><br><sub><b>Las herramientas que Windows esconde,</b> o cualquier comando en una consola.</sub></td>
    <td width="50%" valign="top"><img alt="Páginas de ajustes de Windows" src="docs/neomatrix-dock/start-system.jpg" width="100%"><br><sub><b>Directo al ajuste</b> que buscas.</sub></td>
  </tr>
</table>

¿Prefieres el diseño clásico o el Inicio de Windows? Cada botón del ratón y la tecla Windows pueden abrir uno distinto.

## Widgets dentro del Dock

<img alt="El Dock con iconos y los widgets de música, reloj, rendimiento, Claude y GitHub" src="docs/neomatrix-dock/dock.jpg" width="100%">

Van **entre tus iconos**, donde los arrastres, como tarjeta o en una línea: música con controles, reloj con clima y calendario, rendimiento
(CPU, memoria, GPU NVIDIA, disco y red), límites de tu plan de Claude (de un archivo local, sin claves) y contribuciones de GitHub.

<img alt="Calendario abierto sobre el reloj del Dock" src="docs/neomatrix-dock/calendar.jpg" width="100%">

## Los colores de tu fondo, también si es animado

El Dock, la isla y el menú toman el color de la imagen, **también con Wallpaper Engine**. O eliges el tuyo.

<img alt="neomatrix-dock en tema claro" src="docs/neomatrix-dock/light.jpg" width="100%">

## En cualquier borde

Abajo, arriba, a la izquierda o a la derecha, con el tamaño, la separación y el orden que quieras. Puede ocultarse solo.

<img alt="El Dock en vertical a la derecha" src="docs/neomatrix-dock/vertical.jpg" width="100%">

## La isla: reloj, iconos y controles, en la esquina que elijas

La otra mitad de la barra de Windows (reloj, iconos, sonido, red, seguridad y notificaciones) pasa a ser una isla pequeña. Puede ir en
**cualquiera de las cuatro esquinas**, en su orden normal o **en espejo**:

<img alt="La misma isla en las cuatro esquinas: en espejo, con todos los iconos, naranja con los iconos en dos filas y con el color del Dock" src="docs/neomatrix-dock/island-corners.jpg" width="100%">

| Tú decides | Opciones |
|---|---|
| **Dónde** | Arriba o abajo, a la izquierda o a la derecha |
| **Orden** | Normal o en espejo |
| **Iconos** | Unos pocos y el resto tras una flecha, o todos; compactos; en dos filas; ocultar el que quieras |
| **Color** | El del Dock, un segundo color del fondo, uno elegido por ti, o cristal |
| **Forma** | Redondeo, opacidad y distancia al borde |
| **Cuándo se ve** | Siempre, u oculta hasta que acercas el puntero, con las esperas que fijes |
| **Si se ve** | Apágala y vuelve la barra de Windows |

El Dock y la isla pueden llevar cada uno su color:

<img alt="Dock violeta e isla naranja" src="docs/neomatrix-dock/island-own-colours.jpg" width="100%">

Al pulsar sus símbolos se abre el **centro de control**: red, Bluetooth, la música, el volumen con su salida y el brillo de cada monitor que lo permita.

<img alt="Centro de control abierto desde la isla" src="docs/neomatrix-dock/island-control-centre.jpg" width="70%">

### HyperIsland: avisos que aparecen y se van

Una cápsula crece un momento cuando algo cambia: volumen, brillo, canción, auriculares, cargador, idioma del teclado, Bloq Mayús, modo avión, una
copia larga o un USB que ya se puede retirar. También funciona con la barra de Windows.

<img alt="HyperIsland con el volumen y Bloq Mayús" src="docs/neomatrix-dock/hyperisland.jpg" width="60%">

<sub>HyperIsland y el centro de control vienen de RustyFiles. La isla separada, sus esquinas, el espejo, su color propio y los avisos sin el Dock son
de neomatrix-dock.</sub>

## En qué se diferencia

| | neomatrix-dock | [Seelen UI](https://github.com/eythaann/Seelen-UI) | [Windhawk](https://github.com/ramensoftware/windhawk) | [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) | [YASB](https://github.com/amnweb/yasb) |
|---|---|---|---|---|---|
| **Qué es** | Dock, Inicio y widgets | Entorno de escritorio completo | Catálogo de mods para Windows | Transparencia de la barra | Barra de estado |
| **Interfaz** | Nativa, dibujada por la GPU | Tecnología web (Tauri) | Modifica la de Windows | Modifica la de Windows | Python y QML |
| **Widgets entre los iconos del Dock** | Sí, se arrastran | En barra y escritorio | Según el mod | No | En su barra |
| **Colores del fondo** | Sí, con Wallpaper Engine | Sí | Según el mod | No | Según el tema |
| **Gestor de archivos incluido** | Sí, RustyFiles | No | No | No | No |
| **Licencia** | MIT | AGPL-3.0 | GPL-3.0 | GPL-3.0 | Ver su repositorio |

<sub>Según la documentación pública de cada proyecto, diciembre de 2026. Son buenos proyectos con otros objetivos: Seelen UI tiene gestor de ventanas en
mosaico y motor de temas, y Windhawk llega a sitios a los que este no llega.</sub>

## Qué es nuevo y qué viene de RustyFiles

| Añadido por neomatrix-dock | De RustyFiles |
|---|---|
| Menú Inicio de grupos y bloques, categorías y herramientas | Gestor de archivos, comprimidos, vistas previas, motor de copia |
| Cinco widgets dentro del Dock | El Dock original, su ampliación y su Inicio clásico |
| Modo cápsula, con una isla aparte en cualquier esquina | HyperIsland, centro de control y bandeja |
| Colores del fondo y colores propios | Dibujo por GPU con su versión de GPUI |
| Bordes superior e izquierdo, orden inverso, tamaño y separación | Bordes derecho e inferior, temas, 49 idiomas |
| Forma de la barra de Windows 10 y avisos propios sin el Dock | Ajustes, instalador y protección ante fallos |
| Un vigilante que reinicia el Dock si falla | |

## Probarlo

**[Descarga la última versión](https://github.com/neomatrixcode/neomatrix-dock/releases/latest)** (Windows 10 y 11, Intel o AMD de 64 bits). Descomprime la carpeta y abre `neomatrix-dock.exe`: no se instala
nada ni hacen falta permisos de administrador. El Dock, la isla, el menú Inicio y tres widgets salen encendidos, y los ajustes se quedan en esa carpeta. Para
quitarlo, apaga el Dock en Ajustes, cierra el programa y borra la carpeta.

Es una versión temprana y **aún sin firmar**: Windows puede avisar con «Windows protegió su PC». Cada versión publica el SHA-256 de su archivo, o puedes compilarla.

<details>
<summary><b>Compilar desde el código</b></summary>

Necesitas [Rust](https://rustup.rs) 1.95 o posterior y las Visual Studio Build Tools con «Desarrollo para el escritorio con C++».

```powershell
git clone https://github.com/neomatrixcode/neomatrix-dock
cd neomatrix-dock
cargo run --release --locked -p rf-app --bin rustyfiles
```

Después activa **Ajustes › Dock y shell › Dock** y **Solo la cápsula**. Compilado así comparte ajustes con RustyFiles si lo tienes instalado: copia antes
`%APPDATA%\rustyfiles`.

</details>

Por dentro el programa sigue llamándose *rustyfiles*. Con el fondo de cristal en Windows 10, el Dock no sale en las capturas de pantalla; con el sólido, que es
el de la descarga, sí.

## Apoya el proyecto

Lo siguiente: instalador firmado con actualizaciones, identidad propia dentro del programa, GPU AMD e Intel, pruebas en Windows 11 y widgets de terceros.
El patrocinio paga la firma de código, el equipo de pruebas y el tiempo.

<p align="center">
  <a href="https://github.com/sponsors/neomatrixcode"><img alt="Patrocinar a neomatrixcode en GitHub" src="https://img.shields.io/badge/Patrocinar_neomatrix--dock-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

Empresas e inversores: escríbeme desde [mis enlaces](https://linktr.ee/neomatrix). Si lo que más usas es el gestor de archivos,
[apoya también a Özer Güzel](https://github.com/sponsors/gelenmedya): sin RustyFiles esto no existiría.

## Créditos y licencia

MIT. RustyFiles es © 2026 Özer Güzel y sus [colaboradores](https://github.com/gelenmedya/rustyfiles/graphs/contributors); los añadidos son © 2026 Josué Acevedo. Ver [LICENSE](LICENSE).
El fondo, la carátula y los iconos de las capturas pertenecen a sus dueños.
