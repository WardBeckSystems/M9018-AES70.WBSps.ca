/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * AES70, a tab of CONTROL: the faces of the Tap's AES70 (Open Control Architecture) device.
 *
 * - AES70 DEVICE: CONTROL (controllers may set), the port and where it is served, the counts.
 * - AES70 OBJECTS: every parameter as its object: number, path, class and value, with a filter.
 *
 * The Tap does the work (this repository's rust/: OCP.1 (Open Control Protocol 1) on TCP (Transmission Control Protocol) :9018, GET / POST /api/aes70
 * and GET /api/aes70/objects). The face polls only while it is shown. Used by the XTM's (Ward-Beck XTM console's)
 * src/views/discovery-view.ts.
 */

import './aes70.css';
import { ShownTimer } from '../../src/modules/visible-loop';
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { tapBase } from '../../src/core/tap-base';

/** The model number: the port it works on. */
const MODEL = 'M9018';
const DAEMON = tapBase();
const POLL_MILLISECONDS = 1000;

/** The reply of GET /api/aes70. */
interface Status { port: number; serving: boolean; local_only: boolean | null; control: boolean; objects: number; modules: number; controllers: number }
/** The reply of GET /api/aes70/objects. */
interface Objects { total: number; objects: { number: number; path: string; class: string; value: unknown }[] }

/** Escapes text for HTML (HyperText Markup Language). */
const escapeHtml = (value: unknown) =>
  String(value ?? '').replace(/[&<>"]/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[character]!));

/** The AES70 DEVICE and AES70 OBJECTS modules. */
export class Aes70View {
  private status: Status | null = null;

  constructor(private element: HTMLElement) {}

  /** Draws the modules, connects the keys and starts the polls. */
  build(): this {
    const top = `<div class="dv-m498-top"><span>WBS</span><i class="dv-screw"></i><span>${MODEL}</span></div>`;
    this.element.innerHTML = `
      <section class="dv-m498 aes70-device" data-rack-break="page" data-rack-group="AES70" data-rack-units="3" style="--rack-units:3" aria-label="AES70 DEVICE">
        ${top}<div class="wbs-mod-does">AES70 DEVICE</div>
        <div class="aes70-card">
          <div><button type="button" class="wbs-key dv-key" data-aes70="control" aria-pressed="false" title="Controllers may set while it is lit; off, AES70 is read only">CONTROL</button></div>
          <div class="aes70-port" data-aes70-port></div>
          <div data-aes70-where></div>
          <div class="aes70-counts" data-aes70-counts></div>
        </div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>
      <section class="dv-m498 aes70-objects" data-rack-group="AES70" data-rack-units="5" style="--rack-units:5" aria-label="AES70 OBJECTS">
        ${top}<div class="wbs-mod-does">OBJECTS</div>
        <div class="aes70-card">
          <label class="aes70-field">PATH<input data-aes70-filter value="faders/1/" spellcheck="false" autocomplete="off"></label>
          <div data-aes70-total></div>
          <div class="snmp-tree" data-aes70-list></div>
        </div>
        <i class="dv-screw dv-screw-bottom"></i>
      </section>`;
    this.find('[data-aes70="control"]').addEventListener('click', () => {
      if (!this.status) return;
      fetch(`${DAEMON}/api/aes70`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ control: !this.status.control }) })
        .then((response) => response.json())
        .then((status: Status) => this.render(status))
        .catch(() => this.render(null));
    });
    registerApiHover((hovered) => this.apiOf(hovered));
    new ShownTimer(POLL_MILLISECONDS, () => this.poll()).watch(this.find('.aes70-device'));
    new ShownTimer(POLL_MILLISECONDS, () => this.pollObjects()).watch(this.find('.aes70-objects'));
    return this;
  }

  private find<Found extends HTMLElement>(selector: string): Found { return this.element.querySelector<Found>(selector)!; }

  private read<Reply>(path: string): Promise<Reply> {
    return fetch(`${DAEMON}${path}`, { cache: 'no-store' }).then((response) => (response.ok ? response.json() : Promise.reject(response.status)));
  }

  private poll(): void {
    this.read<Status>('/api/aes70').then((status) => this.render(status)).catch(() => this.render(null));
  }

  private pollObjects(): void {
    const filter = this.find<HTMLInputElement>('[data-aes70-filter]').value.trim();
    this.read<Objects>(`/api/aes70/objects?filter=${encodeURIComponent(filter)}`)
      .then((reply) => {
        this.find('[data-aes70-total]').textContent = `${reply.total} OBJECTS${reply.total > reply.objects.length ? ` · ${reply.objects.length} SHOWN` : ''}`;
        this.find('[data-aes70-list]').innerHTML = reply.objects.map((object) =>
          `<div class="aes70-row" title="class ${object.class}"><span>${object.number}</span><span class="aes70-path">${escapeHtml(object.path)}</span><span class="snmp-v">${escapeHtml(object.value)}</span></div>`).join('');
      })
      .catch(() => {});
  }

  private render(status: Status | null): void {
    this.status = status;
    const controlKey = this.find('[data-aes70="control"]');
    controlKey.classList.toggle('dv-on', !!status?.control);
    controlKey.setAttribute('aria-pressed', String(!!status?.control));
    this.find('[data-aes70-port]').textContent = !status ? 'NO TAP' : `PORT ${status.port}${status.serving ? '' : ' SHUT'}`;
    this.find('[data-aes70-where]').textContent = !status ? '' : !status.serving ? 'NOT SERVED: THE PORT IS TAKEN'
      : `OCP.1 ON TCP · ${status.local_only ? 'THIS COMPUTER ONLY' : 'THE NETWORK · BONJOUR'}`;
    this.find('[data-aes70-counts]').innerHTML = !status ? '' : ([['OBJECTS', status.objects], ['BLOCKS', status.modules], ['CONTROLLERS', status.controllers]] as const)
      .map(([name, count]) => `<span><b>${count}</b> ${name}</span>`).join('');
  }

  /** Gives what a control here is on the Tap, for the card that a resting pointer opens. */
  private apiOf(hovered: Element): ApiTarget | null {
    if (!this.element.contains(hovered) || !(hovered as HTMLElement).closest('[data-aes70="control"]')) return null;
    return { module: 'AES70', does: 'Every parameter an AES70 object over OCP.1 on TCP :9018', control: 'CONTROL', value: this.status?.control ? 'on' : 'off', range: 'true | false', method: 'POST', path: '/api/aes70', body: { control: !this.status?.control }, read: '/api/aes70 → control' };
  }
}
