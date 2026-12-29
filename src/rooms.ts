import { useEffect, useState } from "react";
import { onRoomState, roomState, type RoomState } from "./api";

// Коды комнат — только на этом компьютере: свой, чтобы друзьям не слать новый каждый вечер,
// и друзей, у которых уже были.
const OWN = "effort.room.own";
const FRIENDS = "effort.room.friends";
const MAX_FRIENDS = 12;

export interface Friend {
  code: string;
  nick: string;
}

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Не запомнилось — комната всё равно работает.
  }
}

export const ownCode = () => read(OWN);
export const rememberOwn = (code: string) => write(OWN, code);

export function readFriends(): Friend[] {
  try {
    const list: unknown = JSON.parse(read(FRIENDS) ?? "[]");
    if (!Array.isArray(list)) return [];
    return list
      .filter((item) => typeof item?.code === "string" && typeof item?.nick === "string")
      .slice(0, MAX_FRIENDS);
  } catch {
    return [];
  }
}

export function rememberFriend(friend: Friend) {
  const others = readFriends().filter((item) => item.code !== friend.code);
  write(FRIENDS, JSON.stringify([friend, ...others].slice(0, MAX_FRIENDS)));
}

export function forgetFriend(code: string): Friend[] {
  const left = readFriends().filter((item) => item.code !== code);
  write(FRIENDS, JSON.stringify(left));
  return left;
}

const NO_ROOM: RoomState = {
  role: null,
  code: "",
  link: "connecting",
  game: null,
  world: false,
  address: null,
  peers: [],
};

/** Комната, в которой сейчас лаунчер. */
export function useRoom(): RoomState {
  const [room, setRoom] = useState(NO_ROOM);
  useEffect(() => {
    let live = true;
    let heard = false;
    const stop = onRoomState((state) => {
      heard = true;
      if (live) setRoom(state);
    });
    // После подписки: иначе изменение между чтением и подпиской потерялось бы.
    void stop
      .then(roomState)
      .then((state) => {
        if (live && !heard) setRoom(state);
      })
      .catch(() => {});
    return () => {
      live = false;
      void stop.then((off) => off());
    };
  }, []);
  return room;
}
