import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  asAppError,
  createRoom,
  joinRoom,
  leaveRoom,
  type AppError,
  type Instance,
  type RoomPeer,
  type RoomState,
} from "../api";
import { copyText } from "../clipboard";
import { describeError, useT } from "../i18n";
import { forgetFriend, ownCode, readFriends, rememberFriend, rememberOwn } from "../rooms";
import { Glyph } from "./GlassIcons";
import { Sheet } from "./Library";
import { TrashIcon } from "./icons";
import { loaderNames } from "./loaders";
import "./together.css";

interface Props {
  instance: Instance;
  room: RoomState;
  /** Игра этой сборки уже запущена (или запускается). */
  busy: boolean;
  close: () => void;
  onPlay: (joinRoom: boolean) => void;
}

/** «Играть вместе»: создать комнату или войти по коду. Комната живёт и с закрытым окном. */
export function Together({ instance, room, busy, close, onPlay }: Props) {
  const t = useT();
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  async function run(action: () => Promise<void>) {
    setWorking(true);
    setError(null);
    try {
      await action();
    } catch (err) {
      setError(asAppError(err));
    } finally {
      setWorking(false);
    }
  }

  const leave = () => run(leaveRoom);
  return (
    <Sheet title={t("room.title")} close={close}>
      <div className="together" aria-busy={working}>
        {room.role === null && (
          <Entrance
            working={working}
            onCreate={(code) => run(() => createRoom(instance.id, code))}
            onJoin={(code) => run(() => joinRoom(code))}
          />
        )}
        {room.role === "host" && (
          <HostRoom
            room={room}
            instance={instance}
            busy={busy}
            working={working}
            onLeave={leave}
            onNewCode={() => run(() => createRoom(instance.id, null))}
            onPlay={() => onPlay(false)}
          />
        )}
        {room.role === "guest" && (
          <GuestRoom
            room={room}
            instance={instance}
            busy={busy}
            working={working}
            onLeave={leave}
            onPlay={() => onPlay(true)}
          />
        )}
        {error && <p role="alert">{describeError(error, t)}</p>}
      </div>
    </Sheet>
  );
}

function Entrance({
  working,
  onCreate,
  onJoin,
}: {
  working: boolean;
  onCreate: (code: string | null) => void;
  onJoin: (code: string) => void;
}) {
  const t = useT();
  const [code, setCode] = useState("");
  const [friends, setFriends] = useState(readFriends);

  function submit(event: FormEvent) {
    event.preventDefault();
    if (code.trim()) onJoin(code);
  }

  return (
    <>
      <section>
        <h3>{t("room.joinTitle")}</h3>
        <form className="room-join" onSubmit={submit}>
          <input
            className="finder room-code"
            value={code}
            onChange={(event) => setCode(event.currentTarget.value)}
            placeholder="XXXX-XXXX-XXXX-XXXX"
            aria-label={t("room.code")}
            autoComplete="off"
            spellCheck={false}
            maxLength={40}
          />
          <button className="room-action" type="submit" disabled={working || !code.trim()}>
            {t("room.join")}
          </button>
        </form>
        {friends.length > 0 && (
          <ul className="room-friends" aria-label={t("room.recent")}>
            {friends.map((friend) => (
              <li key={friend.code}>
                <button
                  className="room-friend"
                  disabled={working}
                  onClick={() => onJoin(friend.code)}
                >
                  <Glyph name="together" size={20} />
                  <span>
                    {friend.nick}
                    <small>{friend.code}</small>
                  </span>
                </button>
                <button
                  className="orb"
                  title={t("room.forget")}
                  aria-label={`${t("room.forget")}: ${friend.nick}`}
                  onClick={() => setFriends(forgetFriend(friend.code))}
                >
                  <TrashIcon size={16} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section>
        <h3>{t("room.createTitle")}</h3>
        <p>{t("room.createHint")}</p>
        <button className="room-action" disabled={working} onClick={() => onCreate(ownCode())}>
          {t("room.create")}
        </button>
      </section>
    </>
  );
}

interface RoomProps {
  room: RoomState;
  instance: Instance;
  busy: boolean;
  working: boolean;
  onLeave: () => void;
  onPlay: () => void;
}

function HostRoom({
  room,
  instance,
  busy,
  working,
  onLeave,
  onPlay,
  onNewCode,
}: RoomProps & { onNewCode: () => void }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const timer = useRef(0);

  useEffect(() => rememberOwn(room.code), [room.code]);
  useEffect(() => () => clearTimeout(timer.current), []);

  async function copy() {
    if (!(await copyText(room.code))) return;
    setCopied(true);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(false), 2000);
  }

  return (
    <>
      <Beacon on={room.link === "online"}>
        {t(room.link === "online" ? "room.hostOnline" : "room.connecting")}
      </Beacon>
      <section>
        <h3>{t("room.code")}</h3>
        <output className="room-code">{room.code}</output>
        <div className="room-buttons">
          <button className="room-action" onClick={() => void copy()}>
            {t(copied ? "room.copied" : "room.copy")}
          </button>
          <button className="button" disabled={working} onClick={onNewCode}>
            {t("room.newCode")}
          </button>
        </div>
        <p>{t("room.codeHint")}</p>
      </section>
      <section>
        <h3>{t("room.world")}</h3>
        <Beacon on={room.world}>{t(room.world ? "room.worldOpen" : "room.worldClosed")}</Beacon>
        {!room.world && <p>{t("room.worldHint")}</p>}
      </section>
      <section>
        <h3>{t("room.friends")}</h3>
        {room.peers.length > 0 ? <Peers peers={room.peers} /> : <p>{t("room.nobody")}</p>}
      </section>
      <div className="room-buttons">
        {!busy && !room.world && (
          <button className="room-action" onClick={onPlay}>
            {t("room.launch", { name: instance.name })}
          </button>
        )}
        <button className="button" disabled={working} onClick={onLeave}>
          {t("room.close")}
        </button>
      </div>
    </>
  );
}

function GuestRoom({ room, instance, busy, working, onLeave, onPlay }: RoomProps) {
  const t = useT();
  const host = room.peers[0];
  const online = room.link === "online";
  const { game } = room;
  // Другая версия игры точно не пустит, другое ядро — почти всегда.
  const mismatch =
    online &&
    game !== null &&
    (game.mcVersion !== instance.mcVersion || game.loader.kind !== instance.loader.kind);

  useEffect(() => {
    if (host) rememberFriend({ code: room.code, nick: host.nick });
  }, [room.code, host?.nick]);

  const status = {
    connecting: "room.connecting",
    waiting: "room.hostAway",
    full: "room.full",
    online: room.world ? "room.worldReady" : "room.worldNotYet",
  } as const;

  return (
    <>
      <Beacon on={online && room.world}>{t(status[room.link])}</Beacon>
      {online && game && (
        <section>
          <h3>{t("room.hostPlays")}</h3>
          <p className="room-game">
            {game.name}
            <small>
              {game.mcVersion} · {loaderNames[game.loader.kind]}
            </small>
          </p>
          {mismatch && (
            <p role="alert">
              {t("room.mismatch", {
                name: instance.name,
                version: `${instance.mcVersion} · ${loaderNames[instance.loader.kind]}`,
              })}
            </p>
          )}
        </section>
      )}
      {online && (
        <section>
          <h3>{t("room.friends")}</h3>
          <Peers peers={room.peers} />
        </section>
      )}
      {online && room.world && room.address && (
        <p>{t("room.manual", { address: room.address })}</p>
      )}
      <div className="room-buttons">
        {!busy && (
          <button className="room-action" disabled={!online || !room.world} onClick={onPlay}>
            {t("room.enter")}
          </button>
        )}
        <button className="button" disabled={working} onClick={onLeave}>
          {t("room.leave")}
        </button>
      </div>
    </>
  );
}

function Beacon({ on, children }: { on: boolean; children: string }) {
  return (
    <p className={on ? "room-status on" : "room-status"} role="status">
      <i />
      {children}
    </p>
  );
}

function Peers({ peers }: { peers: RoomPeer[] }) {
  const t = useT();
  const relay = peers.some((peer) => peer.relay);
  const [slow, setSlow] = useState(false);

  // Первые секунды через релей идут все, предупреждаем только о том, кто там остался.
  useEffect(() => {
    setSlow(false);
    if (!relay) return;
    const timer = window.setTimeout(() => setSlow(true), 10_000);
    return () => clearTimeout(timer);
  }, [relay]);

  return (
    <>
      <ul className="room-peers">
        {peers.map((peer) => (
          <li key={peer.id}>
            <span>{peer.nick}</span>
            {peer.latencyMs !== null && (
              <small>
                {t(peer.relay ? "room.viaRelay" : "room.direct", { ms: peer.latencyMs })}
              </small>
            )}
          </li>
        ))}
      </ul>
      {slow && <p role="status">{t("room.slow")}</p>}
    </>
  );
}
