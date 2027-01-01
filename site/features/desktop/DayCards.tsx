import type { ComponentType } from "react";

import styles from "./day.module.css";
import { Icon } from "./icons";

const TASKS = ["Answer the letter", "Water the plants", "Book the train"];
const WEEK = ["M", "T", "W", "T", "F", "S", "S"];
const HABITS = [
  { name: "Walk", done: [0, 1, 3] },
  { name: "Read", done: [0, 1, 2, 3] },
];

/** The digits of 14:32, three dots wide and five high. */
const DIGITS = ["010110010010111", "101101111001001", "000010000010000", "111001011001111", "111001111100111"];

function Dots({ digits }: { digits: string[] }) {
  return (
    <div className={styles.dots}>
      {digits.map((digit, index) => (
        <span key={index}>
          {[...digit].map((dot, place) => (
            <i key={place} data-on={dot === "1" || undefined} />
          ))}
        </span>
      ))}
    </div>
  );
}

function Song() {
  return (
    <div className={styles.song}>
      <span className={styles.cover}>
        <Icon name="music" />
      </span>
      <div>
        <b>Morning light</b>
        <small>What you listen to</small>
        <span className={styles.progress}>
          <i style={{ width: "42%" }} />
        </span>
      </div>
    </div>
  );
}

function Tasks() {
  return (
    <div className={styles.list}>
      <b>Tasks</b>
      {TASKS.map((task, index) => (
        <span key={task} data-done={index === 0 || undefined}>
          <i />
          {task}
        </span>
      ))}
    </div>
  );
}

function Moon() {
  return (
    <div className={styles.row}>
      <svg viewBox="0 0 40 40" aria-hidden="true">
        <circle cx="20" cy="20" r="18" className={styles.shade} />
        <path d="M20 2a18 18 0 0 1 0 36a24 24 0 0 0 0-36" />
      </svg>
      <div>
        <b>Moon</b>
        <small>Its phase tonight</small>
      </div>
    </div>
  );
}

function Water() {
  return (
    <div className={styles.list}>
      <b>Water</b>
      <small>5 of 8 glasses</small>
      <span className={styles.glasses}>
        {Array.from({ length: 8 }, (_, glass) => (
          <i key={glass} data-on={glass < 5 || undefined} />
        ))}
      </span>
    </div>
  );
}

function Countdown() {
  return (
    <div className={styles.list}>
      <strong>12</strong>
      <small>days to the holiday</small>
    </div>
  );
}

function Line() {
  return <p className={styles.quote}>Another line every day, from a list of your own.</p>;
}

function Notes() {
  return (
    <div className={styles.list}>
      <b>Notes</b>
      <small>Write here. It stays on this computer.</small>
    </div>
  );
}

function Photos() {
  return (
    <div className={styles.photos}>
      <i />
      <i />
      <i />
    </div>
  );
}

function MoodBoard() {
  return (
    <div className={styles.board}>
      <i />
      <i />
      <i />
      <i />
      <i />
    </div>
  );
}

function Habits() {
  return (
    <div className={styles.habits}>
      <b>Habits</b>
      {WEEK.map((day, index) => (
        <small key={index}>{day}</small>
      ))}
      {HABITS.map(({ name, done }) => [
        <span key={name}>{name}</span>,
        ...WEEK.map((_, day) => <i key={`${name}-${day}`} data-on={done.includes(day) || undefined} />),
      ])}
    </div>
  );
}

function Book() {
  return (
    <div className={styles.row}>
      <span className={styles.spine} />
      <div>
        <b>The book you read</b>
        <small>Page 128 of 320</small>
        <span className={styles.progress}>
          <i style={{ width: "40%" }} />
        </span>
      </div>
    </div>
  );
}

/** The cards of a day and of decoration, by the widgets they show. */
export const DAY_CARDS: Record<string, ComponentType> = {
  "now-playing": Song,
  tasks: Tasks,
  moon: Moon,
  water: Water,
  countdown: Countdown,
  "dot-clock": () => <Dots digits={DIGITS} />,
  "line-of-the-day": Line,
  notes: Notes,
  photos: Photos,
  "mood-board": MoodBoard,
  habits: Habits,
  book: Book,
};
