export type MessageType =
  | 'device.register'
  | 'device.heartbeat'
  | 'pairing.initiate'
  | 'pairing.claim'
  | 'device.revoked';

export interface MessageEnvelope<T = unknown> {
  version: '1.0';
  msg_id: string;
  type: MessageType;
  timestamp: string;
  sender_device_id: string;
  target_device_id?: string | null;
  payload: T;
  signature: string;
}
