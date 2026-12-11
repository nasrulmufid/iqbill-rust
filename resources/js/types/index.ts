export type UserRole = 'super_admin' | 'finance' | 'noc' | 'customer';

export type AuthUser = {
    id: number;
    name: string;
    email: string | null;
    username: string | null;
    phone: string | null;
    role: UserRole;
    is_staff: boolean;
    is_active: boolean;
    must_change_password: boolean;
    requires_initial_password_change: boolean;
};

export type SharedProps = {
    appName: string;
    auth: {
        user: AuthUser | null;
    };
    flashStatus: string | null;
    sumopodEnvironment: string;
    jakartaDate: string;
};
