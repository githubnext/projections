import { Inject, Injectable } from '@nestjs/common';
import { AuditLogger } from './audit.logger';

/** What the module provides under the controller's token: its `store` property is another token's. */
@Injectable()
export class AlternateController {
  @Inject(AuditLogger) readonly store: AuditLogger;
}
