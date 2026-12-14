import { Module } from '@nestjs/common';
import { PaymentsModule } from '../payments/payments.module';
import { AlternateController } from './alternate.controller';
import { AuditLogger } from './audit.logger';
import { OrdersController } from './orders.controller';
import { OrdersRepository } from './orders.repository';
import { OrdersService } from './orders.service';
import { RequestContext } from './request-context';
import { CLOCK, type Clock } from './tokens';

export function systemClock(): Clock {
  return { now: () => new Date() };
}

// The controller's token is a provider too, of another class: both inject a `store` property, each a different token.
@Module({
  imports: [PaymentsModule],
  controllers: [OrdersController],
  providers: [
    OrdersService,
    OrdersRepository,
    RequestContext,
    AuditLogger,
    { provide: OrdersController, useClass: AlternateController },
    { provide: CLOCK, useFactory: systemClock },
  ],
})
export class OrdersModule {}
