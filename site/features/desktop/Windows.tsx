import { asset } from "@/shared/site";

import styles from "./windows.module.css";
import { Icon, type IconName } from "./icons";
import { box } from "./units";

const PLACES = ["Home", "Desktop", "Documents", "Downloads", "Pictures", "Music"];
const FILES: [name: string, size: string, icon: IconName][] = [
  ["Projects", "", "folder"],
  ["Invoices", "", "folder"],
  ["Roadmap 2027.md", "14 KB", "file"],
  ["Budget.xlsx", "86 KB", "file"],
  ["Photo 01.jpg", "3.2 MB", "photo"],
  ["Photo 02.jpg", "2.9 MB", "photo"],
];
const PINNED: [name: string, icon: IconName][] = [
  ["Browser", "globe"],
  ["Editor", "code"],
  ["Mail", "mail"],
  ["Music", "music"],
  ["Photos", "photo"],
  ["Terminal", "terminal"],
  ["Settings", "settings"],
];

/** A window of Tessera Files. */
export function FilesWindow() {
  return (
    <div className={styles.window} style={box(64, 132, 640, 420)}>
      <div className={styles.title}>
        <img src={asset("/files.png")} alt="" />
        Documents
      </div>
      <div className={styles.path}>This PC › C: › Users › Documents</div>
      <ul className={styles.places}>
        {PLACES.map((name) => (
          <li key={name} data-on={name === "Documents" || undefined}>
            <Icon name="folder" />
            {name}
          </li>
        ))}
      </ul>
      <ul className={styles.files}>
        {FILES.map(([name, size, icon], index) => (
          <li key={name} data-on={index === 2 || undefined}>
            <Icon name={icon} />
            {name}
            <span>{size}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The Start menu "Pinned". */
export function StartMenu() {
  return (
    <div className={styles.window} style={box(370, 210, 540, 486)}>
      <div className={styles.search}>
        <Icon name="search" />
        Apps, files, settings, 12 * 9
      </div>
      <b className={styles.heading}>Pinned</b>
      <div className={styles.pinned}>
        <span>
          <img src={asset("/files.png")} alt="" />
          Files
        </span>
        {PINNED.map(([name, icon]) => (
          <span key={name}>
            <i>
              <Icon name={icon} />
            </i>
            {name}
          </span>
        ))}
      </div>
      <div className={styles.account}>
        <i />
        <span>You</span>
        <Icon name="power" />
      </div>
    </div>
  );
}

/** The popup of the weather plugin. */
export function WeatherPopup() {
  return (
    <div className={styles.window} style={box(910, 372, 340, 226)}>
      <div className={styles.weather}>
        <img src={asset("/plugins/weather.png")} alt="" />
        <b>18°</b>
        <span>Partly cloudy</span>
      </div>
      <ol className={styles.days}>
        {[19, 17, 15, 16, 20].map((degrees, day) => (
          <li key={day}>
            <span>{["Fri", "Sat", "Sun", "Mon", "Tue"][day]}</span>
            <i style={{ height: `${(degrees - 11) * 10}%` }} />
            {degrees}°
          </li>
        ))}
      </ol>
    </div>
  );
}
