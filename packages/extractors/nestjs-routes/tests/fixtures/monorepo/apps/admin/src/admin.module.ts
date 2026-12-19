import { Module } from '@nestjs/common';
import { RouterModule, Routes } from '@nestjs/core';
import { AuditModule, ConsoleModule, UsersModule } from './modules';

const routes: Routes = [{ path: 'reports', module: ConsoleModule }];

@Module({
  imports: [
    RouterModule.register([
      {
        path: 'console',
        module: ConsoleModule,
        children: [{ path: 'users', module: UsersModule }, AuditModule],
      },
    ]),
    RouterModule.register(routes),
  ],
})
export class AdminModule {}
